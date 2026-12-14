use crate::config::read_text;
use std::{path::Path, time::SystemTime};

pub struct Host {
    pub os: Option<String>,
    pub kernel: Option<String>,
    pub hostname: Option<String>,
    pub arch: &'static str,
    pub pid: u32,
    pub version: &'static str,
    pub start: SystemTime,
}
fn clean(value: &str) -> Option<String> {
    let v = value.trim();
    (!v.is_empty() && v.len() <= 256 && !v.chars().any(char::is_control)).then(|| v.to_owned())
}
fn os_name(file: &str) -> Option<String> {
    file.lines()
        .find_map(|line| line.strip_prefix("PRETTY_NAME="))
        .and_then(|v| clean(v.trim_matches(['"', '\''])))
}
impl Host {
    pub fn collect(os_path: &str, start: SystemTime) -> Self {
        let field = |p: &str| read_text(Path::new(p)).ok().and_then(|s| clean(&s));
        Self {
            os: read_text(Path::new(os_path)).ok().and_then(|s| os_name(&s)),
            kernel: field("/proc/sys/kernel/osrelease"),
            hostname: field("/proc/sys/kernel/hostname"),
            arch: std::env::consts::ARCH,
            pid: std::process::id(),
            version: env!("CARGO_PKG_VERSION"),
            start,
        }
    }
    pub fn complete(&self) -> bool {
        self.os.is_some() && self.kernel.is_some() && self.hostname.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn os_fixture() {
        assert_eq!(
            os_name("ID=test\nPRETTY_NAME=\"Test OS\"").as_deref(),
            Some("Test OS")
        );
        assert_eq!(os_name("ID=test"), None);
        assert!(clean("invalid\nvalue").is_none());
    }
    #[test]
    fn local_process() {
        let host = Host::collect("/nonexistent/inm-os-release", SystemTime::now());
        assert_eq!(host.pid, std::process::id());
        assert!(host.os.is_none());
        assert!(!host.complete());
        if let Ok(actual) = std::fs::read_to_string("/proc/sys/kernel/osrelease") {
            assert_eq!(host.kernel.as_deref(), Some(actual.trim()));
        }
    }
}
