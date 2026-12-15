#[path = "telegram.rs"]
pub mod telegram;
use crate::{capacity, central, external};
use inm_server::{
    config, infrastructure, network,
    transport::{self, Feed},
    wire::*,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, VecDeque},
    io::Write,
    time::Instant,
};
pub type Values = BTreeMap<String, Option<f64>>;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Policy {
    rule: Vec<Rule>,
    webhook: Option<Feed>,
    #[serde(default)]
    maintenance_until: u64,
    #[serde(default)]
    network: bool,
    #[serde(default)]
    external: bool,
    #[serde(default)]
    panel: bool,
    #[serde(default)]
    diagnosis: bool,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Rule {
    id: String,
    metric: String,
    warning: f64,
    critical: f64,
    clear: f64,
    count: u32,
    window: u64,
    cooldown: u64,
    #[serde(default)]
    low: bool,
    #[serde(default)]
    missing: bool,
    #[serde(default)]
    webhook: bool,
}
#[derive(Default, Serialize, Deserialize)]
struct Track {
    level: u8,
    candidate: u8,
    count: u32,
    since: u64,
    last: u64,
    last_notice: u64,
    ack: bool,
    silence: u64,
    dirty: bool,
}
#[derive(Clone, Serialize, Deserialize)]
struct Event {
    #[serde(default)]
    high: bool,
    #[serde(default)]
    notify: bool,
    seq: u64,
    id: String,
    at: u64,
    metric: String,
    value: Option<f64>,
    state: String,
    recommendation: String,
}
#[derive(Serialize, Deserialize)]
struct Delivery {
    seq: u64,
    next: u64,
    attempt: u32,
    at: u64,
    endpoint: String,
    state: String,
}
#[derive(Default, Serialize, Deserialize)]
pub struct State {
    #[serde(default)]
    maintenance: bool,
    pub at: u64,
    pub values: Values,
    tracks: BTreeMap<String, Track>,
    history: VecDeque<Event>,
    pending: VecDeque<Delivery>,
    seq: u64,
    lost: u64,
    accepted: u64,
}
impl Rule {
    fn valid(&self) -> bool {
        valid(&self.id)
            && !self.metric.is_empty()
            && self.metric.len() <= 128
            && self
                .metric
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"_.-".contains(&c))
            && [self.warning, self.critical, self.clear]
                .iter()
                .all(|v| v.is_finite())
            && (if self.low {
                self.clear > self.warning && self.warning > self.critical
            } else {
                self.clear < self.warning && self.warning < self.critical
            })
            && (1..=1000).contains(&self.count)
            && self.window <= 86400
            && (30..=604800).contains(&self.cooldown)
    }
    fn evaluate(
        &self,
        t: &mut Track,
        input: Option<f64>,
        now: u64,
        maintenance: bool,
    ) -> Option<(u8, bool)> {
        if now <= t.last {
            return None;
        }
        if now - t.last > 120 {
            t.count = 0;
        }
        t.last = now;
        let v = if self.missing {
            f64::from(u8::from(input.is_none()))
        } else if let Some(v) = input {
            v
        } else {
            t.count = 0;
            return None;
        };
        let sign = if self.low { -1. } else { 1. };
        let desired = if v * sign >= self.critical * sign {
            2
        } else if v * sign >= self.warning * sign {
            t.level.max(1)
        } else if v * sign <= self.clear * sign {
            0
        } else {
            t.count = 0;
            return None;
        };
        if t.candidate != desired || t.count == 0 {
            t.count = 0;
            t.since = now;
            t.candidate = desired;
        }
        t.count = t.count.saturating_add(1);
        if t.count < self.count || now - t.since < self.window {
            return None;
        }
        let changed = t.level != desired;
        if changed {
            t.level = desired;
            t.ack = false;
            t.dirty = true;
        }
        let allowed = !maintenance && now >= t.silence;
        let notify = allowed
            && (t.dirty
                || (desired > 0 && !t.ack && now.saturating_sub(t.last_notice) >= self.cooldown));
        if notify {
            t.last_notice = now;
            t.dirty = false;
        }
        (changed || notify).then_some((desired, notify))
    }
}
fn destination(f: &Feed) -> String {
    hex(&openssl::sha::sha256(
        format!("{}:{}:{}:{}", f.ip, f.host, f.port, f.path).as_bytes(),
    ))
}
impl State {
    fn step(&mut self, policy: &Policy, now: u64, values: Values) -> R<()> {
        if now <= self.at {
            return Err("duplicate or reversed clock".into());
        }
        self.at = now;
        self.maintenance = policy.maintenance_until > now;
        self.values = values;
        self.tracks
            .retain(|id, _| policy.rule.iter().any(|r| &r.id == id));
        for rule in &policy.rule {
            let v = self.values.get(&rule.metric).copied().flatten();
            let t = self.tracks.entry(rule.id.clone()).or_default();
            let Some((level, notify)) = rule.evaluate(t, v, now, policy.maintenance_until > now)
            else {
                continue;
            };
            self.seq = self.seq.checked_add(1).ok_or("sequence exhausted")?;
            let state = ["recovered", "warning", "critical"][level as usize].to_owned();
            let advice = if rule.missing {
                "Check source freshness and collector availability"
            } else if level == 0 {
                "Confirm continued coverage"
            } else if rule.metric.starts_with("network.") {
                "Compare independent targets and local connectivity"
            } else {
                "Check sustained usage, configured limit and source health"
            };
            self.history.push_back(Event {
                high: !rule.low && !rule.missing,
                notify,
                seq: self.seq,
                id: rule.id.clone(),
                at: now,
                metric: rule.metric.clone(),
                value: v,
                state: state.clone(),
                recommendation: advice.into(),
            });
            if self.history.len() > 512 {
                self.history.pop_front();
            }
            if notify && rule.webhook {
                let f = policy.webhook.as_ref().ok_or("missing route")?;
                if self.pending.len() >= 256 {
                    self.lost = self.lost.saturating_add(1);
                } else {
                    self.pending.push_back(Delivery {
                        seq: self.seq,
                        next: now,
                        attempt: 0,
                        at: now,
                        endpoint: destination(f),
                        state,
                    });
                }
            }
        }
        Ok(())
    }
}
const FILE: &str = "incidents.json";
pub fn read() -> R<State> {
    load(FILE, 4 * 1024 * 1024)
}
fn commit(s: &State) -> R<()> {
    let raw = serde_json::to_vec(s)?;
    if raw.len() > 4 * 1024 * 1024 {
        return Err("state capacity".into());
    }
    save(FILE, &raw)
}
fn policy() -> R<Policy> {
    load_policy("alerts.toml")
}
fn load_policy(path: &str) -> R<Policy> {
    let p: Policy = toml::from_str(&config::read_text(path.as_ref())?)?;
    let mut ids = std::collections::BTreeSet::new();
    if !(1..=64).contains(&p.rule.len())
        || p.rule
            .iter()
            .any(|r| !r.valid() || !ids.insert(&r.id) || r.webhook && p.webhook.is_none())
        || p.webhook.as_ref().is_some_and(|f| f.validate().is_err())
    {
        return Err("invalid policy".into());
    }
    Ok(p)
}
fn runtime() -> R<tokio::runtime::Runtime> {
    Ok(tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?)
}
pub fn secret(name: &str) -> R<String> {
    use std::io::Read;
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
    let file = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW)
        .open(name)?;
    let meta = file.metadata()?;
    if !meta.is_file() || meta.permissions().mode() & 0o077 != 0 {
        return Err("private file required".into());
    }
    let mut s = String::new();
    file.take(4097).read_to_string(&mut s)?;
    if s.len() > 4096 || s.trim().is_empty() {
        return Err("invalid secret".into());
    }
    Ok(s.trim().to_owned())
}
fn send(s: &mut State, p: &Policy) -> R<()> {
    let now = now()?;
    let Some(d) = s.pending.front_mut() else {
        return Ok(());
    };
    if now.saturating_sub(d.at) > 604800 || d.attempt >= 32 {
        s.pending.pop_front();
        s.lost = s.lost.saturating_add(1);
        return commit(s);
    }
    if now < d.next {
        return Ok(());
    }
    let f = p
        .webhook
        .as_ref()
        .filter(|f| destination(f) == d.endpoint)
        .ok_or("route changed")?;
    let key = secret("webhook.key")?;
    if key.len() < 32 {
        return Err("key too short".into());
    }
    let data = serde_json::to_vec(
        &serde_json::json!({"event":d.seq,"at":d.at,"state":d.state,"sent_at":now}),
    )?;
    let k = openssl::pkey::PKey::hmac(key.as_bytes())?;
    let mut signer = openssl::sign::Signer::new(openssl::hash::MessageDigest::sha256(), &k)?;
    let signature = hex(&signer.sign_oneshot_to_vec(&data)?);
    d.next = now + ((5u64 << d.attempt.min(9)).min(1800));
    d.attempt += 1;
    commit(s)?;
    runtime()?
        .block_on(f.post(&data, Some(&signature)))
        .map_err(|_| "delivery pending")?;
    s.pending.pop_front();
    s.accepted = s.accepted.saturating_add(1);
    commit(s)
}
fn collect(p: &Policy) -> R<Values> {
    let snap = infrastructure::collect(Instant::now());
    let mut v: Values = snap
        .values
        .iter()
        .map(|(k, x)| (k.clone(), x.map(|n| n as f64)))
        .collect();
    let limits = if std::path::Path::new("capacity.toml").try_exists()? {
        capacity::Limits::parse(&config::read_text("capacity.toml".as_ref())?)?
    } else {
        capacity::Limits::default()
    };
    for (key, n) in ["cpu", "memory", "swap", "disk", "link", "connections"]
        .iter()
        .zip(capacity::readings(&snap.values, &limits))
    {
        v.insert(format!("capacity.{key}_bp"), n.map(|n| n as f64));
    }
    if p.external {
        let mut buf = Vec::new();
        let result = external::collect("external.toml", &mut buf);
        if buf.is_empty() {
            result?;
        }
        for line in std::str::from_utf8(&buf)?.lines() {
            let row: serde_json::Value = serde_json::from_str(line)?;
            v.insert(
                format!("external.{}", row["source"].as_str().ok_or("source")?),
                row["sample"]["value"].as_f64(),
            );
        }
    }
    if p.panel {
        let panel = crate::panel::fetch("panel.toml");
        v.insert(
            "panel.fetch_failed".into(),
            Some(u8::from(panel.is_err()).into()),
        );
        if let Ok(data) = panel {
            v.insert(
                "panel.core_up".into(),
                data.core_up.map(|b| u8::from(b).into()),
            );
            for (name, value) in [
                ("active", data.active),
                ("online", data.online),
                ("total", data.total),
                ("disabled", data.disabled),
                ("expired", data.expired),
                ("seen_2m", data.seen_2m),
                ("seen_24h", data.seen_24h),
                ("incoming_bytes", data.incoming_bytes),
                ("outgoing_bytes", data.outgoing_bytes),
                ("reported_online", data.reported_online),
                ("online_nodes", data.online_nodes),
                ("healthy_nodes", data.healthy_nodes),
                ("inbounds", data.inbounds),
                ("connections", data.connections),
            ] {
                v.insert(format!("panel.{name}"), value.map(|n| n as f64));
            }
        }
    }
    if p.network {
        let cfg = config::load(&["--config", "config.toml"])?;
        let tls = network::prepare(&cfg.targets)?;
        let rt = runtime()?;
        let began = Instant::now();
        let mut due: BTreeMap<String, u64> = load("check-times.json", 8192)?;
        due.retain(|name, _| cfg.targets.iter().any(|t| t.name == *name));
        let mut targets = cfg.targets;
        targets.sort_by_key(|t| due.get(&t.name).copied().unwrap_or_default());
        for t in targets {
            let at = now()?;
            if due.get(&t.name).is_some_and(|next| *next > at) {
                continue;
            }
            if began.elapsed() + t.deadline > std::time::Duration::from_secs(30) {
                break;
            }
            due.insert(t.name.clone(), at + t.interval.as_secs());
            save("check-times.json", &serde_json::to_vec(&due)?)?;
            let start = Instant::now();
            let r = rt
                .block_on(async {
                    tokio::time::timeout(t.deadline, transport::exchange(&t.grant, tls.as_ref()))
                        .await
                })
                .unwrap_or(Err(transport::Error::Timeout));
            let mut put = |key: &str, val: Option<f64>| {
                v.insert(format!("network.{}.{key}", t.name), val);
            };
            let reply = r.as_ref().ok();
            let echo = reply.and_then(|s| s.echo.as_ref());
            let success =
                r.is_ok() && echo.is_none_or(|a| !a.is_empty()) && start.elapsed() < t.deadline;
            put(
                "failed",
                match r {
                    Err(transport::Error::Unsupported | transport::Error::Local) => None,
                    _ => Some(u8::from(!success).into()),
                },
            );
            put(
                "elapsed_ms",
                success.then(|| start.elapsed().as_secs_f64() * 1000.),
            );
            if let Some(times) = echo {
                put("loss_bp", Some((3 - times.len()) as f64 * 10000. / 3.));
                if !times.is_empty() {
                    put(
                        "rtt_us",
                        Some(times.iter().sum::<u64>() as f64 / times.len() as f64),
                    );
                }
                if times.len() > 1 {
                    put(
                        "jitter_us",
                        Some(
                            times.windows(2).map(|p| p[1].abs_diff(p[0])).sum::<u64>() as f64
                                / (times.len() - 1) as f64,
                        ),
                    );
                }
            }
            if let Some(exp) = reply.and_then(|s| s.expiry_unix) {
                put(
                    "certificate_days",
                    Some(exp.saturating_sub(now()?) as f64 / 86400.),
                );
            }
        }
    }
    if p.diagnosis {
        let mut out = Vec::new();
        crate::diagnosis::evaluate(
            &config::read_text("evidence.toml".as_ref())?,
            now()?,
            &mut out,
        )?;
        for l in std::str::from_utf8(&out)?.lines() {
            if let Some(k) = l
                .strip_prefix("direction=outbound kind=")
                .and_then(|s| s.split_whitespace().next())
            {
                v.insert(format!("diagnosis.{k}"), Some(1.));
            }
        }
    }
    v.extend(central::metrics(now()?)?);
    Ok(v)
}
pub fn command(args: &[&str]) -> R<()> {
    private()?;
    let _guard = lock("incidents.lock")?;
    let mut s = read()?;
    match args {
        [] => (),
        ["validate", path] => {
            load_policy(path)?;
            return Ok(());
        }
        ["check"] => {
            let p = policy()?;
            let samples = collect(&p)?;
            s.step(&p, now()?, samples)?;
            commit(&s)?;
        }
        ["send"] => send(&mut s, &policy()?)?,
        ["ack", id] => {
            let t = s
                .tracks
                .get_mut(*id)
                .filter(|t| t.level > 0)
                .ok_or("unknown incident")?;
            t.ack = true;
            commit(&s)?;
        }
        ["silence", id, until] => {
            s.tracks.get_mut(*id).ok_or("unknown rule")?.silence = until.parse()?;
            commit(&s)?;
        }
        _ => return Err("unknown alerts command".into()),
    }
    writeln!(std::io::stdout(), "{}", serde_json::to_string(&s)?)?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> Policy {
        toml::from_str(include_str!("../../../configs/alerts.toml")).unwrap()
    }
    #[test]
    fn sustained_escalation_and_recovery() {
        let p = fixture();
        let mut s = State::default();
        let mut step = |i, x| {
            s.step(&p, i, [("cpu.busy_bp".to_string(), x)].into())
                .unwrap()
        };
        step(30, Some(8500.));
        step(60, None);
        step(90, Some(8500.));
        step(120, Some(8500.));
        step(150, Some(9800.));
        step(180, Some(9800.));
        step(210, None);
        step(240, Some(7600.));
        step(270, Some(0.));
        step(300, Some(0.));
        assert_eq!(
            s.history
                .iter()
                .map(|e| e.state.as_str())
                .collect::<Vec<_>>(),
            ["warning", "critical", "recovered"]
        );
    }
    #[test]
    fn bounded_history_and_restart() {
        let mut p = fixture();
        p.rule.truncate(1);
        p.rule[0].webhook = true;
        p.webhook = Some(
            toml::from_str("host='example.org'\nip='192.0.2.1'\nport=443\npath='/notice'").unwrap(),
        );
        let mut s = State::default();
        for i in 1..=1400 {
            s.step(
                &p,
                i * 30,
                [(
                    "cpu.busy_bp".into(),
                    Some(if (i - 1) % 4 < 2 { 9999. } else { 0. }),
                )]
                .into(),
            )
            .unwrap();
        }
        let s: State = serde_json::from_slice(&serde_json::to_vec(&s).unwrap()).unwrap();
        assert_eq!(
            (s.history.len(), s.pending.len(), s.lost, s.accepted),
            (512, 256, 444, 0)
        );
    }
    #[test]
    fn cooldown_and_maintenance() {
        let p = fixture();
        let mut t = Track::default();
        let r = &p.rule[0];
        assert!(r.evaluate(&mut t, Some(9999.), 30, true).is_none());
        assert_eq!(r.evaluate(&mut t, Some(9999.), 60, true), Some((2, false)));
        assert_eq!(r.evaluate(&mut t, Some(9999.), 90, false), Some((2, true)));
        assert!(r.evaluate(&mut t, Some(9999.), 120, false).is_none());
    }
}
