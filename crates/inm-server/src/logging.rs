//! One process-scoped sink. Only the writer thread touches its private descriptor.
use std::{
    fs::File,
    io::{self, Write},
    os::fd::AsFd,
    sync::{
        atomic::{AtomicU64, Ordering::Relaxed},
        mpsc::{SyncSender, sync_channel},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

const RECORD: usize = 1024;
const CAPACITY: usize = 32;
#[derive(Default)]
pub struct Health {
    pub dropped: AtomicU64,
    pub failed: AtomicU64,
    pub delivered: AtomicU64,
    pub outstanding: AtomicU64,
}
pub static HEALTH: Health = Health {
    dropped: AtomicU64::new(0),
    failed: AtomicU64::new(0),
    delivered: AtomicU64::new(0),
    outstanding: AtomicU64::new(0),
};

#[derive(Clone)]
pub struct Sink(SyncSender<Box<[u8]>>);

impl Write for Sink {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        // Acknowledge consumption to tracing, never ask it to report a sink error.
        HEALTH.outstanding.fetch_add(1, Relaxed);
        if bytes.len() > RECORD || self.0.try_send(bytes.into()).is_err() {
            HEALTH.outstanding.fetch_sub(1, Relaxed);
            HEALTH.dropped.fetch_add(1, Relaxed);
        }
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

pub fn start() -> io::Result<(Sink, JoinHandle<()>)> {
    let (tx, rx) = sync_channel::<Box<[u8]>>(CAPACITY);
    let mut output = io::stderr()
        .as_fd()
        .try_clone_to_owned()
        .map(File::from)
        .ok();
    let worker = thread::Builder::new()
        .name("log-sink".into())
        .spawn(move || {
            for record in rx {
                // One attempt per record, including EPIPE, short writes and interruptions.
                let ok = output
                    .as_mut()
                    .is_some_and(|f| matches!(f.write(&record),Ok(n) if n==record.len()));
                let counter = if ok {
                    &HEALTH.delivered
                } else {
                    &HEALTH.failed
                };
                counter.fetch_add(1, Relaxed);
                HEALTH.outstanding.fetch_sub(1, Relaxed);
            }
        })?;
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
    let _ = worker.join();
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
        assert_eq!(rx.try_recv().unwrap().len(), RECORD);
        HEALTH.outstanding.fetch_sub(1, Relaxed);
    }
    sink.write_all(b"recovered").unwrap();
    assert_eq!(&*rx.try_recv().unwrap(), b"recovered");
    HEALTH.outstanding.fetch_sub(1, Relaxed);
}
