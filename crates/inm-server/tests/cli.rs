#![forbid(unsafe_code)]
use std::{
    io::{BufRead, BufReader},
    process::{Child, Command, Output, Stdio},
    sync::mpsc,
    time::{Duration, Instant},
};

fn command() -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_inm-monitor"));
    cmd.env_clear();
    cmd
}
fn invoke(args: &[&str], code: i32) -> Output {
    let out = command().args(args).output().unwrap();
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
    assert_eq!(cmd.output().unwrap().status.code(), Some(2));
    assert!(
        cmd.args(["--set", "health_secs=30"])
            .output()
            .unwrap()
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

struct Service(Child);
impl Drop for Service {
    fn drop(&mut self) {
        if self.0.try_wait().unwrap().is_none() {
            self.0.kill().unwrap();
            self.0.wait().unwrap();
        }
    }
}

#[test]
fn linux_signals_stop_service() {
    for signal in ["-INT", "-TERM"] {
        let mut service = Service(command().arg("run").stderr(Stdio::piped()).spawn().unwrap());
        let stderr = service.0.stderr.take().unwrap();
        let (tx, rx) = mpsc::channel();
        let reader = std::thread::spawn(move || {
            for line in BufReader::new(stderr).lines() {
                if tx.send(line.unwrap()).is_err() {
                    break;
                }
            }
        });
        let until = Instant::now() + Duration::from_secs(5);
        let wait_for = |state: &str| {
            loop {
                let line = rx
                    .recv_timeout(until.saturating_duration_since(Instant::now()))
                    .unwrap();
                if line.contains(state) {
                    break;
                }
            }
        };
        wait_for("event=\"startup\"");
        wait_for("event=\"health\"");
        // Test harness only. Send a fixed signal to our own child without a shell.
        assert!(
            Command::new("kill")
                .args([signal, &service.0.id().to_string()])
                .status()
                .unwrap()
                .success()
        );
        wait_for("state=Stopping");
        wait_for("state=Stopped");
        while service.0.try_wait().unwrap().is_none() {
            assert!(Instant::now() < until);
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(service.0.wait().unwrap().success());
        reader.join().unwrap();
    }
}
