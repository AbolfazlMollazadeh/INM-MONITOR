//! Compact batch envelope. Each observation inherits node, epoch and sequence.
//! Within that tuple the metric label is unique.
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{SystemTime, UNIX_EPOCH},
};
pub type R<T> = Result<T, Box<dyn std::error::Error>>;
pub const FRAME: usize = 65536;
pub const SERVER: &str = "receiver.inm.invalid";
pub fn now() -> R<u64> {
    Ok(SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs())
}
pub fn random() -> R<String> {
    let mut b = [0; 32];
    openssl::rand::rand_bytes(&mut b)?;
    Ok(hex(&b))
}
pub fn hex(b: &[u8]) -> String {
    b.iter().map(|n| format!("{n:02x}")).collect()
}
pub fn valid(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 32
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}
pub fn private() -> R<()> {
    if fs::metadata(".")?.permissions().mode() & 0o077 != 0 {
        return Err("use a private directory (0700)".into());
    }
    Ok(())
}
pub fn lock(name: &str) -> R<File> {
    let f = OpenOptions::new()
        .create(true)
        .truncate(false)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .write(true)
        .open(name)?;
    rustix::fs::flock(&f, rustix::fs::FlockOperation::NonBlockingLockExclusive)?;
    Ok(f)
}
pub fn save(path: &str, data: &[u8]) -> R<()> {
    let temp = format!("{path}.next");
    let mut f = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .open(&temp)?;
    f.write_all(data)?;
    f.sync_all()?;
    fs::rename(temp, path)?;
    File::open(".")?.sync_all()?;
    Ok(())
}
pub fn load<T: serde::de::DeserializeOwned + Default>(path: &str, max: u64) -> R<T> {
    match File::open(path) {
        Ok(f) => {
            if f.metadata()?.len() > max {
                return Err("state oversized".into());
            }
            Ok(serde_json::from_reader(f.take(max))?)
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(T::default()),
        Err(e) => Err(e.into()),
    }
}
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Reading {
    pub metric: String,
    pub unit: String,
    pub at: u64,
    pub scope: String,
    pub value: Option<u64>,
    pub status: String,
}
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Batch {
    pub node: String,
    pub epoch: String,
    pub seq: u64,
    pub at: u64,
    pub dropped: u64,
    pub source: String,
    pub provenance: String,
    pub observations: Vec<Reading>,
}
pub fn unit(metric: &str) -> &'static str {
    if metric.ends_with("_bytes") {
        "bytes"
    } else if metric.ends_with("_bp") {
        "basis_points"
    } else if metric.ends_with("_bps") {
        "bits_per_second"
    } else if metric.ends_with("_ms") {
        "milliseconds"
    } else if metric.ends_with("_us") {
        "microseconds"
    } else if metric.ends_with("_unix") {
        "unix_seconds"
    } else if metric.ends_with("_milli") {
        "milli_load"
    } else if metric.contains(".sectors_") {
        "sectors"
    } else {
        "count"
    }
}
impl Batch {
    pub fn check(&self, now: u64) -> bool {
        let mut keys = std::collections::BTreeSet::new();
        valid(&self.node)
            && self.source == "local-linux"
            && self.provenance == "agent"
            && self.epoch.len() == 64
            && self.epoch.bytes().all(|b| b.is_ascii_hexdigit())
            && self.seq > 0
            && self.at <= now + 30
            && now.saturating_sub(self.at) <= 86400
            && (1..=256).contains(&self.observations.len())
            && self.observations.iter().all(|v| {
                let m = &v.metric;
                let scope = if m.starts_with("net.") {
                    "outbound"
                } else if m.starts_with("process.") {
                    "process"
                } else {
                    "host"
                };
                m.len() <= 120
                    && m.split('.').all(|s| {
                        !s.is_empty()
                            && s.bytes()
                                .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
                    })
                    && m.contains('.')
                    && v.scope == scope
                    && keys.insert(m)
                    && v.at <= self.at
                    && self.at - v.at <= 60
                    && v.unit == unit(m)
                    && match v.status.as_str() {
                        "measured" => v.value.is_some(),
                        "unavailable" | "unsupported" | "failed" | "timeout" | "tls" => {
                            v.value.is_none()
                        }
                        _ => false,
                    }
            })
    }
}
pub fn signals() -> R<Arc<AtomicBool>> {
    let stop = Arc::new(AtomicBool::new(false));
    for signal in [libc::SIGINT, libc::SIGTERM] {
        signal_hook::flag::register(signal, stop.clone())?;
    }
    Ok(stop)
}
pub async fn stopping(stop: &AtomicBool) {
    while !stop.load(Ordering::Relaxed) {
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
}
