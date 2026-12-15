//! One local snapshot on the CLI thread. Never run these reads on the executor.
use std::{
    collections::BTreeMap,
    fs,
    io::{Read, Write},
    os::unix::fs::FileTypeExt,
    time::{Duration, Instant, SystemTime},
};

#[derive(Debug)]
pub struct Snapshot {
    pub at: SystemTime,
    pub started: Instant,
    pub values: BTreeMap<String, Option<u64>>,
}
impl Snapshot {
    fn put(&mut self, key: &str, v: Option<u64>) {
        self.values.insert(key.to_owned(), v);
    }
    pub fn print(&self, out: &mut impl Write) -> std::io::Result<()> {
        writeln!(
            out,
            "local_snapshot={:?} stale={}",
            self.at,
            self.started.elapsed() > Duration::from_secs(5)
        )?;
        for (k, v) in &self.values {
            if let Some(n) = v {
                writeln!(out, "{k}={n}")?
            } else {
                writeln!(out, "{k}=unavailable")?
            }
        }
        Ok(())
    }
}
fn read(path: &str) -> Option<String> {
    let mut text = String::new();
    fs::File::open(path)
        .ok()?
        .take(262145)
        .read_to_string(&mut text)
        .ok()?;
    (text.len() <= 262144).then_some(text)
}
fn number(s: &str, n: usize) -> Option<u64> {
    s.split_whitespace().nth(n)?.parse().ok()
}
fn cpu() -> Option<[u64; 8]> {
    let text = read("/proc/stat")?;
    let mut fields = text.lines().next()?.split_whitespace();
    if fields.next()? != "cpu" {
        return None;
    }
    let mut row = [0; 8];
    for v in &mut row {
        *v = fields.next()?.parse().ok()?
    }
    Some(row)
}
fn percent(n: u64, d: u64) -> Option<u64> {
    if n > d || d == 0 {
        return None;
    }
    Some((10000 * n as u128 / d as u128) as u64)
}
fn usage(a: [u64; 8], b: [u64; 8]) -> Option<[u64; 3]> {
    let mut diff = [0; 8];
    for i in 0..8 {
        diff[i] = b[i].checked_sub(a[i])?
    }
    let total = diff.iter().try_fold(0u64, |sum, n| sum.checked_add(*n))?;
    Some([
        percent(total - diff[3] - diff[4] - diff[7], total)?,
        percent(diff[4], total)?,
        percent(diff[7], total)?,
    ])
}
fn mem(text: &str, key: &str) -> Option<u64> {
    let row = text.lines().find(|l| l.starts_with(key))?;
    if row.split_whitespace().nth(2)? != "kB" {
        return None;
    }
    number(row, 1)?.checked_mul(1024)
}
fn label(v: &str) -> bool {
    !v.is_empty()
        && v.len() <= 64
        && v.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b))
}
fn devices(s: &mut Snapshot, net: bool, text: Option<&str>) {
    let (prefix, columns): (&str, &[(&str, usize)]) = if net {
        (
            "interface",
            &[
                ("rx_bytes", 0),
                ("rx_errors", 2),
                ("rx_drops", 3),
                ("tx_bytes", 8),
                ("tx_errors", 10),
                ("tx_drops", 11),
            ],
        )
    } else {
        (
            "block",
            &[
                ("reads", 3),
                ("sectors_read", 5),
                ("writes", 7),
                ("sectors_written", 9),
                ("io_ms", 12),
            ],
        )
    };
    let mut count = 0;
    let mut complete = text.is_some();
    for row in text
        .unwrap_or_default()
        .lines()
        .skip(if net { 2 } else { 0 })
        .take(129)
    {
        let item = if net {
            row.rsplit_once(':')
        } else {
            row.split_whitespace().nth(2).map(|name| (name, row))
        };
        let Some((name, data)) = item else {
            complete = false;
            continue;
        };
        let name = name.trim();
        if count == 128 || !label(name) {
            complete = false;
            continue;
        }
        count += 1;
        for (field, i) in columns {
            s.put(&format!("{prefix}.{name}.{field}"), number(data, *i));
        }
    }
    s.put(&format!("{prefix}.count"), complete.then_some(count));
}
fn states(text: &str) -> Option<[u64; 13]> {
    let mut lines = text.lines();
    if !lines.next()?.split_whitespace().any(|v| v == "st") {
        return None;
    }
    let mut counts = [0; 13];
    for line in lines {
        let state = usize::from_str_radix(line.split_whitespace().nth(3)?, 16).ok()?;
        counts[if state > 12 { 0 } else { state }] += 1;
    }
    Some(counts)
}
fn sockets(s: &mut Snapshot) {
    for suffix in ["", "6"] {
        let family = if suffix.is_empty() { "v4" } else { "v6" };
        let states = read(&format!("/proc/self/net/tcp{suffix}"))
            .as_deref()
            .and_then(states);
        for (i, key) in [
            "unknown",
            "established",
            "syn_sent",
            "syn_recv",
            "fin_wait1",
            "fin_wait2",
            "time_wait",
            "close",
            "close_wait",
            "last_ack",
            "listen",
            "closing",
            "new_syn_recv",
        ]
        .iter()
        .enumerate()
        {
            s.put(&format!("proc_tcp.{family}.{key}"), states.map(|v| v[i]));
        }
        let stat = read(&format!("/proc/self/net/sockstat{suffix}")).unwrap_or_default();
        let sockets = stat
            .lines()
            .find(|l| l.starts_with(&format!("UDP{suffix}: inuse ")))
            .and_then(|l| number(l, 2));
        s.put(&format!("udp.{family}.in_use"), sockets);
        let mib = read(&format!("/proc/self/net/snmp{suffix}")).unwrap_or_default();
        for field in [
            "InDatagrams",
            "OutDatagrams",
            "InErrors",
            "SndbufErrors",
            "RcvbufErrors",
        ] {
            let value = if suffix.is_empty() {
                let mut lines = mib.lines().filter(|l| l.starts_with("Udp:"));
                lines
                    .next()
                    .and_then(|l| l.split_whitespace().position(|v| v == field))
                    .and_then(|i| number(lines.next()?, i))
            } else {
                mib.lines()
                    .find(|l| l.split_whitespace().next() == Some(&format!("Udp6{field}")))
                    .and_then(|l| number(l, 1))
            };
            s.put(&format!("udp.{family}.{field}"), value);
        }
    }
}
fn fixed(s: &str, index: usize) -> Option<u64> {
    let value = s.split_whitespace().nth(index)?.parse::<f64>().ok()?;
    (value.is_finite() && value >= 0.).then(|| (value * 1000.).round() as u64)
}
pub fn collect(start: Instant) -> Snapshot {
    let mut s = Snapshot {
        at: SystemTime::now(),
        started: Instant::now(),
        values: BTreeMap::new(),
    };
    let before = read("/proc/self/net/dev");
    let sample = Instant::now();
    let first = cpu();
    std::thread::sleep(Duration::from_millis(250));
    let after = read("/proc/self/net/dev");
    let interval = sample.elapsed();
    let delta = first.and_then(|a| usage(a, cpu()?));
    for (i, name) in ["busy", "iowait", "steal"].iter().enumerate() {
        s.put(&format!("cpu.{name}_bp"), delta.map(|v| v[i]));
    }
    let load = read("/proc/loadavg").unwrap_or_default();
    for (i, n) in [1, 5, 15].iter().enumerate() {
        s.put(&format!("load.{n}m_milli"), fixed(&load, i))
    }
    let m = read("/proc/meminfo").unwrap_or_default();
    for (name, total, available) in [
        ("memory", "MemTotal:", "MemAvailable:"),
        ("swap", "SwapTotal:", "SwapFree:"),
    ] {
        let all = mem(&m, total);
        let free = mem(&m, available);
        let used = all.and_then(|a| a.checked_sub(free?));
        s.put(&format!("{name}.total_bytes"), all);
        s.put(&format!("{name}.available_bytes"), free);
        s.put(&format!("{name}.used_bytes"), used);
        s.put(
            &format!("{name}.used_bp"),
            used.and_then(|u| percent(u, all?)),
        );
    }
    let disk = rustix::fs::statvfs("/").ok();
    s.put(
        "root.total_bytes",
        disk.as_ref()
            .and_then(|d| d.f_blocks.checked_mul(d.f_frsize)),
    );
    s.put(
        "root.available_bytes",
        disk.as_ref()
            .and_then(|d| d.f_bavail.checked_mul(d.f_frsize)),
    );
    s.put(
        "root.used_bp",
        disk.and_then(|d| percent(d.f_blocks.checked_sub(d.f_bfree)?, d.f_blocks)),
    );
    devices(&mut s, false, read("/proc/diskstats").as_deref());
    devices(&mut s, true, after.as_deref());
    let mut previous = Snapshot {
        at: s.at,
        started: s.started,
        values: BTreeMap::new(),
    };
    devices(&mut previous, true, before.as_deref());
    for (key, old) in previous.values {
        if let Some(prefix) = key.strip_suffix("_bytes") {
            let rate = old.and_then(|n| rate(n, (*s.values.get(&key)?)?, interval));
            s.put(&format!("{prefix}_bps"), rate);
        }
    }
    sockets(&mut s);
    s.put(
        "system.uptime_ms",
        read("/proc/uptime").and_then(|v| fixed(&v, 0)),
    );
    let fds = fs::read_dir("/proc/self/fd").ok().and_then(|dir| {
        let mut count = 0;
        for entry in dir.take(65537) {
            entry.ok()?;
            count += 1;
        }
        (count <= 65536).then_some(count)
    });
    s.put("process.fd_including_reader", fds);
    s.put(
        "process.uptime_ms",
        Some(start.elapsed().as_millis() as u64),
    );
    for (name, path) in [
        ("systemd", "/run/systemd/private"),
        ("docker", "/run/docker.sock"),
    ] {
        s.put(
            &format!("{name}.socket_present"),
            fs::symlink_metadata(path)
                .ok()
                .map(|m| u64::from(m.file_type().is_socket())),
        );
    }
    s
}

fn rate(a: u64, b: u64, dt: Duration) -> Option<u64> {
    let bits = u128::from(b.checked_sub(a)?) * 8;
    (bits
        .checked_mul(1_000_000_000)?
        .checked_div(dt.as_nanos())?)
    .try_into()
    .ok()
}
// Single fixed local query. No arbitrary unit names, arguments or environment.
pub fn services(s: &mut Snapshot) {
    use std::process::Stdio;
    let active = if s.values.get("systemd.socket_present") == Some(&Some(1)) {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .ok()
            .and_then(|rt| {
                rt.block_on(async {
                    let mut child = tokio::process::Command::new("/usr/bin/systemctl")
                        .env_clear()
                        .args([
                            "--no-pager",
                            "--no-ask-password",
                            "is-active",
                            "--quiet",
                            "multi-user.target",
                        ])
                        .stdin(Stdio::null())
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .kill_on_drop(true)
                        .spawn()
                        .ok()?;
                    match tokio::time::timeout(Duration::from_secs(2), child.wait()).await {
                        Ok(Ok(status)) => match status.code() {
                            Some(0) => Some(1),
                            Some(3) => Some(0),
                            _ => None,
                        },
                        _ => {
                            let _ = tokio::time::timeout(Duration::from_millis(250), child.kill())
                                .await;
                            None
                        }
                    }
                })
            })
    } else {
        None
    };
    s.put("systemd.multi_user_active", active);
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cpu_reset() {
        assert_eq!(rate(10, 20, Duration::from_secs(2)), Some(40));
        assert_eq!(rate(20, 1, Duration::from_secs(1)), None);
        assert_eq!(
            usage([0; 8], [20, 0, 10, 40, 20, 0, 0, 10]),
            Some([3000, 2000, 1000])
        );
        assert_eq!(usage([1; 8], [0; 8]), None);
        assert_eq!(usage([1; 8], [1; 8]), None);
    }
    #[test]
    fn scoped_rows() {
        assert_eq!(mem("MemAvailable: 4 kB", "MemAvailable:"), Some(4096));
        assert_eq!(mem("MemTotal: 0 kB", "MemAvailable:"), None);
        assert_eq!(percent(0, 0), None);
        let v = states("sl local remote st\n0: a b 01\n1: c d 0A\n2: e f 06").unwrap();
        assert_eq!((v[1], v[10], v[6]), (1, 1, 1));
        assert_eq!(states("bad"), None);
    }
}
