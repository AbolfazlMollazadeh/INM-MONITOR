//! One process-scoped sink. Only the writer thread touches its private descriptor.
use std::{
    fs::File,
    io::{self, Write},
    os::fd::AsFd,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
        mpsc::{SyncSender, sync_channel},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

const RECORD: usize = 1024;
const CAPACITY: usize = 32;
#[derive(Default)]
pub struct Health {
    pub panics: AtomicU64,
    pub worker_lost: AtomicBool,
    pub dropped: AtomicU64,
    pub failed: AtomicU64,
    pub delivered: AtomicU64,
    pub outstanding: AtomicU64,
}
pub static HEALTH: Health = Health {
    panics: AtomicU64::new(0),
    worker_lost: AtomicBool::new(false),
    dropped: AtomicU64::new(0),
    failed: AtomicU64::new(0),
    delivered: AtomicU64::new(0),
    outstanding: AtomicU64::new(0),
};

// The default hook writes synchronously before unwinding reaches Tokio.
pub fn install_panic_policy() {
    std::panic::set_hook(Box::new(|_| {
        HEALTH.panics.fetch_add(1, Relaxed);
    }));
}

// Until classified, a record abandoned on either side of the channel
// counts as failed. Ownership transfers the accounting obligation.
struct Record {
    bytes: Box<[u8]>,
    result: &'static AtomicU64,
}
impl Drop for Record {
    fn drop(&mut self) {
        self.result.fetch_add(1, Relaxed);
        HEALTH.outstanding.fetch_sub(1, Relaxed);
    }
}

#[derive(Clone)]
pub struct Sink(SyncSender<Record>);

impl Write for Sink {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        // Acknowledge consumption to tracing, never ask it to report a sink error.
        if bytes.len() > RECORD {
            HEALTH.dropped.fetch_add(1, Relaxed);
        } else {
            let record = Record {
                bytes: bytes.into(),
                result: &HEALTH.failed,
            };
            HEALTH.outstanding.fetch_add(1, Relaxed);
            if let Err(e) = self.0.try_send(record) {
                let (std::sync::mpsc::TrySendError::Full(mut rejected)
                | std::sync::mpsc::TrySendError::Disconnected(mut rejected)) = e;
                rejected.result = &HEALTH.dropped;
            }
        }
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

struct WorkerGuard(bool);
impl Drop for WorkerGuard {
    fn drop(&mut self) {
        if !self.0 {
            HEALTH.worker_lost.store(true, Relaxed);
        }
    }
}

fn consume(rx: std::sync::mpsc::Receiver<Record>, mut output: Option<impl Write>) {
    let mut guard = WorkerGuard(false);
    for mut record in rx {
        // A short write or interrupted call leaves the failure disposition.
        if output
            .as_mut()
            .is_some_and(|f| matches!(f.write(&record.bytes),Ok(n) if n==record.bytes.len()))
        {
            record.result = &HEALTH.delivered;
        }
    }
    guard.0 = true;
}

pub fn start() -> io::Result<(Sink, JoinHandle<()>)> {
    let (tx, rx) = sync_channel(CAPACITY);
    let output = io::stderr()
        .as_fd()
        .try_clone_to_owned()
        .map(File::from)
        .ok();
    let worker = thread::Builder::new()
        .name("log-sink".into())
        .spawn(move || consume(rx, output))?;
    Ok((Sink(tx), worker))
}

// Called only at process exit, after dropping every sender. An unresponsive
// descriptor belongs exclusively to this worker and is reclaimed by Linux.
pub fn finish(worker: JoinHandle<()>) {
    let until = Instant::now() + Duration::from_millis(50);
    while !worker.is_finished() {
        if Instant::now() >= until {
            return;
        }
        thread::sleep(Duration::from_millis(1));
    }
    if worker.join().is_err() {
        HEALTH.worker_lost.store(true, Relaxed);
    }
}

#[test]
fn bounded_loss_and_recovery() {
    let (tx, rx) = sync_channel(CAPACITY);
    let mut sink = Sink(tx);
    let before = HEALTH.dropped.load(Relaxed);
    for _ in 0..CAPACITY + 10000 {
        sink.write_all(&[b'x'; RECORD]).unwrap();
    }
    sink.write_all(&[0; RECORD + 1]).unwrap();
    assert_eq!(HEALTH.dropped.load(Relaxed) - before, 10001);
    assert_eq!(HEALTH.outstanding.load(Relaxed), 32);
    for _ in 0..CAPACITY {
        assert_eq!(rx.try_recv().unwrap().bytes.len(), RECORD);
    }
    sink.write_all(b"recovered").unwrap();
    assert_eq!(&*rx.try_recv().unwrap().bytes, b"recovered");
    assert_eq!(HEALTH.outstanding.load(Relaxed), 0);

    struct Broken;
    impl Write for Broken {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            panic!("fixture")
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    let failed = HEALTH.failed.load(Relaxed);
    sink.write_all(b"in flight").unwrap();
    sink.write_all(b"queued").unwrap();
    assert!(
        thread::spawn(move || consume(rx, Some(Broken)))
            .join()
            .is_err()
    );
    assert!(HEALTH.worker_lost.load(Relaxed));
    assert_eq!(HEALTH.outstanding.load(Relaxed), 0);
    assert_eq!(HEALTH.failed.load(Relaxed) - failed, 2);
    sink.write_all(b"rejected").unwrap();
    assert_eq!(HEALTH.dropped.load(Relaxed) - before, 10002);
    assert_eq!(HEALTH.outstanding.load(Relaxed), 0);
}
