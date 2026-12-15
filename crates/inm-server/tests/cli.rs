#![forbid(unsafe_code)]
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    os::unix::fs::{DirBuilderExt, OpenOptionsExt, symlink},
    path::PathBuf,
    process::{Child, Command, ExitStatus, Output, Stdio},
    sync::{
        atomic::{AtomicUsize, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

const LIMIT: Duration = Duration::from_secs(5);

struct Service(Child);
impl Service {
    fn spawn(cmd: &mut Command) -> Self {
        Self(cmd.spawn().unwrap())
    }
    fn wait(&mut self, limit: Duration) -> Option<ExitStatus> {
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
    fn signal(&mut self, signal: &str) {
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
fn utility(name: &str, args: &[&str]) {
    let mut child = Service::spawn(
        Command::new(name)
            .args(args)
            .stdout(Stdio::null())
            .stderr(Stdio::null()),
    );
    assert!(child.wait(LIMIT).unwrap().success());
}
fn command() -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_inm-monitor"));
    cmd.env_clear();
    cmd
}
fn capture(mut pipe: impl Read + Send + 'static) -> mpsc::Receiver<Vec<u8>> {
    let (tx, rx) = mpsc::sync_channel(1);
    thread::spawn(move || {
        let mut output = Vec::new();
        pipe.by_ref().take(65536).read_to_end(&mut output).unwrap();
        io::copy(&mut pipe, &mut io::sink()).unwrap();
        let _ = tx.send(output);
    });
    rx
}
fn output(cmd: &mut Command) -> Output {
    let mut child = Service::spawn(cmd.stdout(Stdio::piped()).stderr(Stdio::piped()));
    let out = capture(child.0.stdout.take().unwrap());
    let err = capture(child.0.stderr.take().unwrap());
    let status = child.wait(LIMIT).expect("command timed out");
    Output {
        status,
        stdout: out.recv_timeout(LIMIT).unwrap(),
        stderr: err.recv_timeout(LIMIT).unwrap(),
    }
}
fn invoke(args: &[&str], code: i32) -> Output {
    let out = output(command().args(args));
    assert_eq!(out.status.code(), Some(code), "{out:?}");
    out
}
#[test]
fn help_and_version() {
    assert!(String::from_utf8_lossy(&invoke(&["--help"], 0).stdout).contains("config validate"));
    assert_eq!(
        invoke(&["--version"], 0).stdout,
        format!("inm-monitor {}\n", env!("CARGO_PKG_VERSION")).as_bytes()
    );
}

#[test]
fn default_file_roundtrip() {
    assert_eq!(
        invoke(&["config", "print-default"], 0).stdout,
        include_bytes!("../../../configs/inm-monitor.toml")
    );
    invoke(
        &[
            "config",
            "validate",
            "--config",
            "../../configs/inm-monitor.toml",
        ],
        0,
    );
}

#[test]
fn invalid_arguments_and_startup() {
    invoke(&["invalid"], 2);
    invoke(&["run", "--config"], 2);
    invoke(&["run", "--set", "mode=distributed"], 2);
    let out = invoke(&["run", "--set", "api_token=private-fixture"], 2);
    assert!(!String::from_utf8_lossy(&out.stderr).contains("private-fixture"));
}

#[test]
fn environment_and_cli_precedence() {
    let mut cmd = command();
    cmd.args(["config", "validate"]).env("INM_HEALTH_SECS", "0");
    assert_eq!(output(&mut cmd).status.code(), Some(2));
    assert!(
        output(cmd.args(["--set", "health_secs=30"]))
            .status
            .success()
    );
}

#[test]
fn doctor_checks_local_runtime() {
    let out = invoke(&["doctor"], 0);
    let s = String::from_utf8(out.stdout).unwrap();
    assert!(s.contains("scope=local-runtime") && s.contains("signals=ready timer=ready"));
}

struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "inm-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::DirBuilder::new().mode(0o700).create(&path).unwrap();
        Self(path)
    }
    fn pipe(&self) -> (File, File, File) {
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
fn fill(pipe: &mut File) {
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
fn read_until(reader: &mut File, needle: &str) -> String {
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
fn service(stderr: File) -> Service {
    Service::spawn(
        command()
            .args([
                "run",
                "--set",
                "shutdown_secs=1",
                "--set",
                "health_secs=1",
                "--set",
                "log_level=trace",
            ])
            .stderr(stderr),
    )
}
fn stop(child: &mut Service, sig: &str) {
    let start = Instant::now();
    child.signal(sig);
    let status = child
        .wait(Duration::from_millis(1600))
        .expect("shutdown timed out");
    assert_eq!(status.code(), Some(0));
    assert!(start.elapsed() < Duration::from_millis(1700));
    assert!(!PathBuf::from(format!("/proc/{}", child.0.id())).exists());
}
#[test]
fn linux_signals_stop_service() {
    for sig in ["-INT", "-TERM"] {
        let dir = Temp::new();
        let (mut r, _fill, w) = dir.pipe();
        let mut child = service(w);
        let logs = read_until(&mut r, "state=Running");
        assert!(logs.contains("event=\"startup\"") && logs.contains("event=\"health\""));
        stop(&mut child, sig);
        let logs = read_until(&mut r, "state=Stopped");
        assert!(logs.contains("state=Stopping"));
    }
}
#[test]
fn full_pipe_from_startup_and_during_shutdown() {
    for startup in [true, false] {
        let dir = Temp::new();
        let (mut r, mut filler, w) = dir.pipe();
        if startup {
            fill(&mut filler);
        }
        let mut child = service(w);
        if startup {
            assert!(child.wait(Duration::from_millis(500)).is_none());
        } else {
            read_until(&mut r, "event=\"sample\"");
            fill(&mut filler);
        }
        // Keep the reader open and deliberately never read before reaping.
        stop(&mut child, "-TERM");
    }
}
#[test]
fn full_pipe_during_operation_and_repeated_signals() {
    let dir = Temp::new();
    let (mut r, mut filler, w) = dir.pipe();
    let mut child = service(w);
    read_until(&mut r, "event=\"sample\"");
    fill(&mut filler);
    assert!(child.wait(Duration::from_millis(2100)).is_none());
    utility(
        "kill",
        &["-INT", &child.0.id().to_string(), &child.0.id().to_string()],
    );
    assert!(child.wait(Duration::from_millis(1600)).unwrap().success());
}
#[test]
fn disconnected_sink_survives_multiple_intervals() {
    for after in [false, true] {
        for sig in ["-INT", "-TERM"] {
            let dir = Temp::new();
            let (r, _fill, w) = dir.pipe();
            let mut reader = Some(r);
            if !after {
                reader.take();
            }
            let mut child = service(w);
            if let Some(mut r) = reader {
                read_until(&mut r, "state=Running");
            }
            assert!(child.wait(Duration::from_millis(2150)).is_none());
            stop(&mut child, sig);
        }
    }
}
#[test]
fn closed_cli_output() {
    for (args, expected) in [
        (&["--help"][..], 1),
        (&["--version"], 1),
        (&["doctor"], 1),
        (&["config", "validate"], 1),
        (&["config", "print-default"], 1),
        (&["invalid"], 2),
        (&["run", "--set", "health_secs=0"], 2),
    ] {
        let dir = Temp::new();
        let (r, _fill, w) = dir.pipe();
        drop(r);
        let mut child = Service::spawn(
            command()
                .args(args)
                .stdout(w.try_clone().unwrap())
                .stderr(w),
        );
        assert_eq!(child.wait(LIMIT).unwrap().code(), Some(expected));
    }
}
#[test]
fn timeout_and_unwinding_cleanup() {
    let mut done = Service::spawn(command().arg("--help").stdout(Stdio::null()));
    assert!(done.wait(LIMIT).unwrap().success());
    drop(done);
    let mut pid = 0;
    let unwind = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut child = Service::spawn(command().arg("run").stderr(Stdio::null()));
        pid = child.0.id();
        assert!(child.wait(Duration::from_millis(50)).is_none());
        panic!("fixture failure");
    }));
    assert!(unwind.is_err() && pid > 0);
    assert!(!PathBuf::from(format!("/proc/{pid}")).exists());
}
#[test]
fn configuration_descriptors() {
    let dir = Temp::new();
    let path = dir.0.join("config");
    let alias = dir.0.join("alias");
    let fifo = dir.0.join("fifo");
    utility("mkfifo", &[fifo.to_str().unwrap()]);
    let validate = |p: &std::path::Path, code| {
        invoke(
            &["config", "validate", "--config", p.to_str().unwrap()],
            code,
        );
    };
    for p in [&dir.0, &path, &fifo] {
        validate(p, 2);
    }
    fs::write(&path, [0xff]).unwrap();
    validate(&path, 2);
    fs::write(&path, [b'#'; 16385]).unwrap();
    validate(&path, 2);
    fs::write(&path, [b'#'; 16384]).unwrap();
    symlink(&path, &alias).unwrap();
    validate(&path, 0);
    validate(&alias, 0);
    thread::scope(|scope| {
        scope.spawn(|| {
            for dst in [&path, &fifo].into_iter().cycle().take(1000) {
                let swap = dir.0.join("new");
                symlink(dst, &swap).unwrap();
                fs::rename(swap, &alias).unwrap();
            }
        });
        for _ in 0..10 {
            let result =
                output(command().args(["config", "validate", "--config", alias.to_str().unwrap()]));
            assert!(matches!(result.status.code(), Some(0 | 2)));
        }
    });
}

fn counter(line: &str, key: &str) -> u64 {
    line.split_whitespace()
        .find_map(|s| s.strip_prefix(key))
        .unwrap()
        .parse()
        .unwrap()
}

#[test]
fn disconnected_reader_recovery_counts_failures() {
    let dir = Temp::new();
    let (reader, _filler, w) = dir.pipe();
    let mut child = service(w);
    drop(reader);
    assert!(child.wait(Duration::from_millis(2200)).is_none());
    let mut r = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NONBLOCK)
        .open(dir.0.join("pipe"))
        .unwrap();
    let logs = read_until(&mut r, "state=Running");
    let health = logs
        .lines()
        .find(|line| line.contains("log_failed="))
        .unwrap();
    assert!(counter(health, "log_failed=") > 0);
    assert!(counter(health, "successful=") >= 2);
    stop(&mut child, "-TERM");
}

#[test]
fn sustained_overflow_then_recovery() {
    let dir = Temp::new();
    let (mut r, mut filler, w) = dir.pipe();
    let mut child = service(w);
    read_until(&mut r, "event=\"sample\"");
    fill(&mut filler);
    // TRACE emits at least three events per second. Keep the 32 slots full
    // long enough to drop records, then observe an independent later snapshot.
    assert!(child.wait(Duration::from_secs(13)).is_none());
    let until = Instant::now() + LIMIT;
    let health = loop {
        assert!(Instant::now() < until);
        let chunk = read_until(&mut r, "log_dropped=");
        if let Some(line) = chunk
            .lines()
            .find(|line| line.contains("log_dropped=") && counter(line, "log_dropped=") > 0)
        {
            break line.to_owned();
        }
    };
    let health = health.as_str();
    assert!(counter(health, "log_dropped=") > 0);
    // A health snapshot can precede the sample at the same instant.
    assert!(counter(health, "successful=") >= 12);
    assert_eq!(counter(health, "log_failed="), 0);
    stop(&mut child, "-INT");
}
