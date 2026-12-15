use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    path::PathBuf,
    process::{Child, Command, ExitStatus, Stdio},
    sync::atomic::{AtomicUsize, Ordering},
    thread,
    time::{Duration, Instant},
};

pub const LIMIT: Duration = Duration::from_secs(5);

pub struct Service(pub Child);
impl Service {
    pub fn spawn(cmd: &mut Command) -> Self {
        Self(cmd.spawn().unwrap())
    }
    pub fn wait(&mut self, limit: Duration) -> Option<ExitStatus> {
        let until = Instant::now() + limit;
        loop {
            if let Some(status) = self.0.try_wait().unwrap() {
                return Some(status);
            }
            if Instant::now() >= until {
                return None;
            }
            thread::sleep(Duration::from_millis(5));
        }
    }
    pub fn signal(&mut self, signal: &str) {
        assert!(self.0.try_wait().unwrap().is_none());
        utility("kill", &[signal, &self.0.id().to_string()]);
    }
}
impl Drop for Service {
    fn drop(&mut self) {
        if !matches!(self.0.try_wait(), Ok(Some(_))) {
            let _ = self.0.kill();
            let until = Instant::now() + LIMIT;
            loop {
                if matches!(self.0.try_wait(), Ok(Some(_))) {
                    return;
                }
                if Instant::now() >= until {
                    let _ = writeln!(io::stderr(), "child cleanup deadline exceeded");
                    return;
                }
                thread::sleep(Duration::from_millis(5));
            }
        }
    }
}
pub fn utility(name: &str, args: &[&str]) {
    let mut child = Service::spawn(
        Command::new(name)
            .args(args)
            .stdout(Stdio::null())
            .stderr(Stdio::null()),
    );
    assert!(child.wait(LIMIT).unwrap().success());
}
pub struct Temp(pub PathBuf);
impl Temp {
    pub fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "inm-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::DirBuilder::new().mode(0o700).create(&path).unwrap();
        Self(path)
    }
    pub fn pipe(&self) -> (File, File, File) {
        let path = self.0.join("pipe");
        utility("mkfifo", &[path.to_str().unwrap()]);
        let r = OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NONBLOCK)
            .open(&path)
            .unwrap();
        let fill = OpenOptions::new()
            .write(true)
            .custom_flags(libc::O_NONBLOCK)
            .open(&path)
            .unwrap();
        let w = OpenOptions::new().write(true).open(path).unwrap();
        (r, fill, w)
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
pub fn fill(pipe: &mut File) {
    for size in [4096, 1] {
        let bytes = [0; 4096];
        let until = Instant::now() + LIMIT;
        loop {
            assert!(Instant::now() < until);
            match pipe.write(&bytes[..size]) {
                Ok(n) => assert!(n > 0),
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                Err(e) => panic!("{e}"),
            }
        }
    }
}
pub fn read_until(reader: &mut File, needle: &str) -> String {
    let until = Instant::now() + LIMIT;
    let mut output = Vec::new();
    let mut bytes = [0; 4096];
    while Instant::now() < until && output.len() < 1024 * 1024 {
        match reader.read(&mut bytes) {
            Ok(0) => break,
            Ok(n) => {
                output.extend_from_slice(&bytes[..n]);
                if output.windows(needle.len()).any(|s| s == needle.as_bytes()) {
                    return String::from_utf8(output).unwrap();
                }
            }
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(5))
            }
            Err(e) => panic!("{e}"),
        }
    }
    panic!("missing event {needle}")
}
pub fn stop(child: &mut Service, sig: &str) {
    let start = Instant::now();
    child.signal(sig);
    let status = child
        .wait(Duration::from_millis(1600))
        .expect("shutdown timed out");
    assert_eq!(status.code(), Some(0));
    assert!(start.elapsed() < Duration::from_millis(1700));
    assert!(!PathBuf::from(format!("/proc/{}", child.0.id())).exists());
}
