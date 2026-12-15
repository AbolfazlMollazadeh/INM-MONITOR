//! Optional single-shot checks. Never pass upstream strings to logs or subprocesses.
use inm_server::{
    config,
    transport::{self, LocalTool},
    wire::{self, R},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::OpenOptions,
    io::{Read, Write},
    os::unix::fs::OpenOptionsExt,
    time::UNIX_EPOCH,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Settings {
    source: Vec<Source>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Source {
    id: String,
    kind: Kind,
    max_age_secs: u64,
    file: Option<String>,
    feed: Option<transport::Feed>,
    target: Option<String>,
    #[serde(default)]
    allow_private: bool,
    #[serde(default)]
    allow_bandwidth: bool,
    interface: Option<String>,
    #[serde(default)]
    allow_loopback: bool,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Kind {
    Zabbix,
    NodeExporter,
    Blackbox,
    Ioda,
    Ooni,
    Ris,
    Routeviews,
    Fping,
    Mtr,
    Traceroute,
    Iperf3,
    Ethtool,
    Vnstat,
}

#[derive(Serialize, Debug)]
struct Sample {
    metric: &'static str,
    value: f64,
    at: u64,
}
fn number(s: &str) -> Option<f64> {
    s.parse::<f64>().ok().filter(|x| x.is_finite() && *x >= 0.)
}
fn single<'a>(mut it: impl Iterator<Item = &'a str>) -> Option<&'a str> {
    let v = it.next()?;
    it.next().is_none().then_some(v)
}
fn parse(kind: Kind, text: &str, mut at: u64) -> Option<Sample> {
    use Kind::*;
    let json = || serde_json::from_str::<Value>(text).ok();
    let (metric, value) = match kind {
        Zabbix if text.trim() == "1" => ("agent.ping", 1.),
        Zabbix => return None,
        NodeExporter | Blackbox => {
            let key = if matches!(kind, Blackbox) {
                "probe_success"
            } else {
                "node_memory_MemAvailable_bytes"
            };
            let raw = single(
                text.lines()
                    .filter(|l| l.split_whitespace().next() == Some(key)),
            )?;
            let mut fields = raw.split_whitespace().skip(1);
            let v = number(fields.next()?)?;
            if fields.next().is_some() || (matches!(kind, Blackbox) && v != 0. && v != 1.) {
                return None;
            }
            (key, v)
        }
        Ioda => {
            let v = json()?;
            let end = v["until"].as_u64()?;
            if v["from"].as_u64()? > end || end > at {
                return None;
            }
            at = end;
            ("outage.score", v["score"].as_f64()?)
        }
        Ooni => {
            let v = json()?;
            let row = &v["result"];
            let n = row["measurement_count"].as_u64()?;
            let a = row["anomaly_count"].as_u64()?;
            if n == 0 || a > n {
                return None;
            }
            ("anomaly.fraction", a as f64 / n as f64)
        }
        Ris | Routeviews => {
            let project = if matches!(kind, Ris) {
                "ris"
            } else {
                "routeviews"
            };
            let mut count = 0;
            let capture = at;
            for row in text.lines().filter(|l| !l.starts_with('#')) {
                let mut f = row.split('|');
                if f.next()? != "U" || !matches!(f.next()?, "A" | "W") {
                    return None;
                }
                let epoch = number(f.next()?)?;
                if epoch.floor() > capture as f64 || f.next()? != project || f.next()?.is_empty() {
                    return None;
                }
                at = at.min(epoch as u64);
                f.nth(2)?.parse::<u32>().ok()?;
                f.next()?.parse::<std::net::IpAddr>().ok()?;
                let (addr, bits) = f.next()?.split_once('/')?;
                let ip = addr.parse::<std::net::IpAddr>().ok()?;
                if bits.parse::<u8>().ok()? > if ip.is_ipv4() { 32 } else { 128 } {
                    return None;
                }
                count += 1;
            }
            if count == 0 {
                return None;
            }
            ("bgp.update_elements", count as f64)
        }
        Fping => {
            let (ip, data) = single(text.lines())?.split_once(" : ")?;
            ip.trim().parse::<std::net::IpAddr>().ok()?;
            let mut sent = 0;
            let mut lost = 0;
            for s in data.split_whitespace() {
                sent += 1;
                if s == "-" {
                    lost += 1;
                } else {
                    number(s)?;
                }
            }
            if sent == 0 {
                return None;
            }
            ("echo.loss_fraction", lost as f64 / sent as f64)
        }
        Mtr => {
            let v = json()?;
            let hubs = v.pointer("/report/hubs")?.as_array()?;
            let loss = hubs.last()?["Loss%"].as_f64()?;
            if loss > 100. {
                return None;
            }
            ("last_hop.loss_fraction", loss / 100.)
        }
        Traceroute => {
            let mut hops = 0;
            for line in text.lines().filter(|l| !l.starts_with("traceroute to ")) {
                let mut fields = line.split_whitespace();
                fields.next()?.parse::<u16>().ok()?;
                if fields.next()?.parse::<std::net::IpAddr>().is_ok() {
                    hops += 1;
                } else if !line.contains('*') {
                    return None;
                }
            }
            if hops == 0 {
                return None;
            }
            ("trace.responding_hops", hops as f64)
        }
        Iperf3 => {
            let v = json()?;
            if v.get("error").is_some() {
                return None;
            }
            (
                "sent.bits_per_second",
                v.pointer("/end/sum_sent/bits_per_second")?.as_f64()?,
            )
        }
        Ethtool => (
            "link.megabits_per_second",
            number(
                single(
                    text.lines()
                        .filter_map(|s| s.trim().strip_prefix("Speed: ")),
                )?
                .strip_suffix("Mb/s")?,
            )?,
        ),
        Vnstat => {
            let v = json()?;
            let [iface] = v["interfaces"].as_array()?.as_slice() else {
                return None;
            };
            if v["jsonversion"].as_str() != Some("2") {
                return None;
            }
            at = iface.pointer("/updated/timestamp")?.as_u64()?.min(at);
            (
                "traffic.rx_bytes",
                iface.pointer("/traffic/total/rx")?.as_u64()? as f64,
            )
        }
    };
    (value.is_finite() && value >= 0.).then_some(Sample { metric, value, at })
}

impl Source {
    fn tool(&self) -> Option<LocalTool<'_>> {
        if let Some(ip) = &self.target {
            if self.interface.is_some() || self.allow_loopback {
                return None;
            }
            let grant =
                |proto, port| transport::authorize(proto, ip, port, "", self.allow_private).ok();
            return match (self.kind, self.allow_bandwidth) {
                (Kind::Fping, false) => Some(LocalTool::Echo(grant("icmp", 0)?)),
                (Kind::Mtr, false) => Some(LocalTool::Path(grant("trace", 0)?)),
                (Kind::Traceroute, false) => Some(LocalTool::Route(grant("trace", 0)?)),
                (Kind::Iperf3, true) => Some(LocalTool::Throughput(grant("tcp", 5201)?)),
                _ => None,
            };
        }
        if self.allow_bandwidth || self.allow_private {
            return None;
        }
        match (self.kind, self.interface.as_deref(), self.allow_loopback) {
            (Kind::Zabbix, None, true) => Some(LocalTool::AgentPing),
            (Kind::Ethtool, Some(i), false) => Some(LocalTool::Link(i)),
            (Kind::Vnstat, Some(i), false) => Some(LocalTool::Traffic(i)),
            _ => None,
        }
    }
    fn valid(&self) -> bool {
        wire::valid(&self.id)
            && (1..=86400).contains(&self.max_age_secs)
            && if let Some(feed) = &self.feed {
                self.file.is_none()
                    && self.target.is_none()
                    && self.interface.is_none()
                    && !self.allow_private
                    && !self.allow_bandwidth
                    && !self.allow_loopback
                    && feed.validate().is_ok()
            } else {
                match &self.file {
                    Some(path) => {
                        !self.allow_loopback
                            && self.target.is_none()
                            && !self.allow_bandwidth
                            && !self.allow_private
                            && self.interface.is_none()
                            && !path.is_empty()
                            && path.len() <= 255
                    }
                    None => self.tool().is_some(),
                }
            }
    }
    async fn sample(&self) -> R<Sample> {
        let (data, stamp) = if let Some(feed) = &self.feed {
            (
                feed.fetch().await.map_err(|_| "feed unavailable")?,
                wire::now()?,
            )
        } else if let Some(path) = &self.file {
            let f = OpenOptions::new()
                .read(true)
                .custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW)
                .open(path)?;
            let meta = f.metadata()?;
            if !meta.is_file() || meta.len() > 524288 {
                return Err("invalid snapshot".into());
            }
            let mut s = String::new();
            (&f).take(524289).read_to_string(&mut s)?;
            if s.len() as u64 != meta.len() || meta.modified()? != f.metadata()?.modified()? {
                return Err("unstable snapshot".into());
            }
            (s, meta.modified()?.duration_since(UNIX_EPOCH)?.as_secs())
        } else {
            let data = transport::local_sample(self.tool().ok_or("unsupported")?)
                .await
                .map_err(|_| "helper unavailable")?;
            (data, wire::now()?)
        };
        if stamp > wire::now()? {
            return Err("clock".into());
        }
        parse(self.kind, &data, stamp).ok_or("unsupported record".into())
    }
}
#[derive(Serialize, Deserialize, Default)]
struct Rate {
    next: u64,
    failures: u8,
}
impl Rate {
    fn reserve(&mut self, now: u64) -> bool {
        if now < self.next {
            return false;
        }
        self.next = now.saturating_add(30 << self.failures.min(4));
        self.failures = self.failures.saturating_add(1);
        true
    }
}
pub fn collect(path: &str, out: &mut impl Write) -> R<()> {
    wire::private()?;
    let cfg: Settings = toml::from_str(&config::read_text(path.as_ref())?)?;
    let mut ids = BTreeSet::new();
    if !(1..=16).contains(&cfg.source.len())
        || !cfg.source.iter().all(|s| s.valid() && ids.insert(&s.id))
    {
        return Err("invalid source".into());
    }
    let _lock = wire::lock("external.lock")?;
    const STATE: &str = "external-rate.json";
    let mut limits: BTreeMap<String, Rate> = wire::load(STATE, 8192)?;
    limits.retain(|id, _| ids.contains(id));
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let mut ok = true;
    for source in &cfg.source {
        let id = &source.id;
        let mut sample = None;
        let status = if !limits.entry(id.clone()).or_default().reserve(wire::now()?) {
            "limited"
        } else {
            if source.allow_bandwidth {
                limits.entry(id.clone()).or_default().next = wire::now()?.saturating_add(3600);
            }
            wire::save(STATE, &serde_json::to_vec(&limits)?)?;
            match rt.block_on(source.sample()) {
                Ok(s)
                    if wire::now()?
                        .checked_sub(s.at)
                        .is_some_and(|age| age <= source.max_age_secs) =>
                {
                    limits.entry(id.clone()).or_default().failures = 0;
                    wire::save(STATE, &serde_json::to_vec(&limits)?)?;
                    sample = Some(s);
                    "fresh"
                }
                Ok(_) => "stale",
                Err(_) => "unavailable",
            }
        };
        ok &= sample.is_some();
        writeln!(
            out,
            "{}",
            serde_json::json!({"source":id,"kind":source.kind,"origin":if source.file.is_some(){"snapshot"}else if source.feed.is_some(){"https"}else{"local_tool"},"status":status,"sample":sample,"checked_at":wire::now()?,"next_check":limits[id].next})
        )?;
    }
    if !ok {
        return Err("incomplete".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{Kind::*, *};
    #[test]
    fn aggregate_formats() {
        for (kind, raw, value) in [
            (Zabbix, "1\n", 1.),
            (
                NodeExporter,
                "# HELP ...\nnode_memory_MemAvailable_bytes 4.2e3",
                4200.,
            ),
            (Blackbox, "probe_success 0", 0.),
            (Ioda, r#"{"from":5,"until":8,"score":2.5}"#, 2.5),
            (
                Ooni,
                r#"{"result":{"anomaly_count":2,"measurement_count":4}}"#,
                0.5,
            ),
            (
                Ris,
                "U|W|8.0|ris|rrc00|||64512|192.0.2.1|192.0.2.0/24||||||",
                1.,
            ),
            (
                Routeviews,
                "U|A|9.0|routeviews|rv|||64512|192.0.2.1|192.0.2.0/24|192.0.2.1|64512||||",
                1.,
            ),
            (Fping, "192.0.2.2 : 1.15 -", 0.5),
            (Mtr, r#"{"report":{"hubs":[{"Loss%":20.0}]}}"#, 0.2),
            (
                Traceroute,
                "traceroute to example\n 1  192.0.2.1  5 ms\n 2  *",
                1.,
            ),
            (
                Iperf3,
                r#"{"end":{"sum_sent":{"bits_per_second":1000}}}"#,
                1000.,
            ),
            (Ethtool, "  Speed: 100Mb/s", 100.),
            (
                Vnstat,
                r#"{"jsonversion":"2","interfaces":[{"updated":{"timestamp":7},"traffic":{"total":{"rx":1234}}}]}"#,
                1234.,
            ),
        ] {
            let result = parse(kind, raw, 10).unwrap();
            assert_eq!(result.value, value, "{kind:?}");
            assert_eq!(
                result.at,
                match kind {
                    Ioda | Ris => 8,
                    Routeviews => 9,
                    Vnstat => 7,
                    _ => 10,
                }
            );
            assert!(parse(kind, "", 10).is_none());
        }
    }
    #[test]
    fn invalid_is_not_zero() {
        for (kind, data) in [
            (Blackbox, "probe_success NaN"),
            (Blackbox, "probe_success 0\nprobe_success 1"),
            (NodeExporter, "node_memory_MemAvailable_bytes -1"),
            (Fping, "192.0.2.1 : ?"),
            (
                Ooni,
                r#"{"result":{"anomaly_count":0,"measurement_count":0}}"#,
            ),
            (Ris, "U|A|1|routeviews|rv|||64512|192.0.2.1|192.0.2.0/24"),
            (Ioda, r#"{"from":1,"until":11,"score":0}"#),
        ] {
            assert!(parse(kind, data, 10).is_none());
        }
    }
    #[test]
    fn bounded_retry() {
        let mut rate = Rate::default();
        for delay in [30, 60, 120, 240, 480, 480] {
            let start = rate.next;
            assert!(rate.reserve(start));
            assert!(!rate.reserve(start + delay - 1));
            assert_eq!(rate.next, start + delay);
        }
    }
    #[test]
    fn strict_sources() {
        for c in [
            "kind='zabbix'",
            "kind='unknown'",
            "kind='node_exporter'\nfile='x'\nallow_loopback=true",
            "kind='ethtool'\ncommand='ignored'",
        ] {
            assert!(
                !toml::from_str::<Source>(&format!("id='test'\nmax_age_secs=60\n{c}"))
                    .is_ok_and(|s| s.valid())
            );
        }
    }
}
#[test]
fn active_consent() {
    let valid = |text: &str| {
        toml::from_str::<Source>(&format!("id='test'\nmax_age_secs=60\n{text}"))
            .is_ok_and(|s| s.valid())
    };
    assert!(valid(
        "kind='iperf3'\ntarget='127.0.0.1'\nallow_private=true\nallow_bandwidth=true"
    ));
    assert!(!valid(
        "kind='iperf3'\ntarget='127.0.0.1'\nallow_private=true"
    ));
    for k in ["mtr", "fping", "traceroute"] {
        assert!(valid(&format!("kind='{k}'\ntarget='192.0.2.1'")));
        assert!(!valid(&format!(
            "kind='{k}'\ntarget='169.254.169.254'\nallow_private=true"
        )));
    }
}
