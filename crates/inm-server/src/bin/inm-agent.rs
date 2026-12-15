#![forbid(unsafe_code)]
use inm_server::{config, infrastructure, network, transport, wire::*};
use serde::{Deserialize, Serialize};
use std::{
    collections::VecDeque,
    io::Write,
    process::ExitCode,
    time::{Duration, Instant},
};
use tokio::time::{sleep_until, timeout};
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Settings {
    node: String,
    ip: String,
    port: u16,
    allow_private: bool,
    max_batches: usize,
    max_bytes: usize,
    retention_secs: u64,
}
impl Settings {
    fn validate(&self) -> R<transport::Grant> {
        if !valid(&self.node)
            || !(1..=128).contains(&self.max_batches)
            || !(131072..=8388608).contains(&self.max_bytes)
            || !(60..=86400).contains(&self.retention_secs)
        {
            return Err("invalid limits".into());
        }
        Ok(transport::authorize(
            "https",
            &self.ip,
            self.port,
            SERVER,
            self.allow_private,
        )?)
    }
}
#[derive(Default, Serialize, Deserialize)]
struct Spool {
    seq: u64,
    dropped: u64,
    pending: VecDeque<Batch>,
}
impl Spool {
    fn trim(&mut self, c: &Settings, now: u64) -> R<()> {
        while !self.pending.is_empty()
            && (self.pending.len() > c.max_batches
                || self
                    .pending
                    .front()
                    .is_some_and(|b| now.saturating_sub(b.at) >= c.retention_secs)
                || serde_json::to_vec(self)?.len() > c.max_bytes / 2)
        {
            if let Some(b) = self.pending.pop_front() {
                self.dropped = self.dropped.saturating_add(b.observations.len() as u64)
            }
        }
        Ok(())
    }
    fn persist(&self) -> R<()> {
        save("spool.json", &serde_json::to_vec(self)?)
    }
}
fn add(b: &mut Batch, name: String, status: &str, value: Option<u64>) {
    let scope = if name.starts_with("net.") {
        "outbound"
    } else if name.starts_with("process.") {
        "process"
    } else {
        "host"
    };
    b.observations.push(Reading {
        unit: unit(&name).into(),
        metric: name,
        at: b.at,
        scope: scope.into(),
        value,
        status: status.into(),
    })
}
async fn probe(b: &mut Batch, t: &network::Target, tls: &transport::Tls) -> R<()> {
    let start = Instant::now();
    let result = timeout(t.deadline, transport::exchange(&t.grant, tls.as_ref()))
        .await
        .unwrap_or(Err(transport::Error::Timeout));
    let name = format!("net.{}.{:?}.{}", t.group, t.grant.protocol(), t.name).to_ascii_lowercase();
    b.at = now()?;
    let result = if start.elapsed() >= t.deadline {
        Err(transport::Error::Timeout)
    } else {
        result
    };
    let mut status = match result {
        Ok(_) => "measured",
        Err(transport::Error::Timeout) => "timeout",
        Err(transport::Error::Unsupported) => "unsupported",
        Err(transport::Error::Tls) => "tls",
        Err(transport::Error::Local) => "unavailable",
        Err(_) => "failed",
    };
    if let Ok(reply) = result {
        if let Some(times) = reply.echo {
            add(
                b,
                format!("{name}.loss_bp"),
                "measured",
                Some((3 - times.len() as u64) * 10000 / 3),
            );
            if times.is_empty() {
                status = "failed"
            } else {
                add(
                    b,
                    format!("{name}.rtt_us"),
                    "measured",
                    Some(times.iter().sum::<u64>() / times.len() as u64),
                );
                if times.len() > 1 {
                    let jitter = times.windows(2).map(|p| p[0].abs_diff(p[1])).sum::<u64>()
                        / (times.len() - 1) as u64;
                    add(b, format!("{name}.jitter_us"), "measured", Some(jitter));
                }
            }
        }
        if let Some(end) = reply.expiry_unix {
            add(b, format!("{name}.expires_unix"), "measured", Some(end))
        }
    }
    add(
        b,
        format!("{name}.elapsed_us"),
        status,
        (status == "measured").then(|| start.elapsed().as_micros() as u64),
    );
    Ok(())
}
async fn run() -> R<()> {
    let _lock = lock("agent.lock")?;
    let stop = signals()?;
    let settings: Settings = toml::from_str(&config::read_text("agent.toml".as_ref())?)?;
    let grant = settings.validate()?;
    let tls = transport::agent_tls()?;
    let config = config::load(&["--config", "config.toml"])?;
    if config.targets.len() > 8
        || config
            .targets
            .iter()
            .any(|t| t.interval.as_secs() % 30 != 0)
        || config
            .targets
            .iter()
            .map(|t| t.deadline.as_secs())
            .sum::<u64>()
            > 12
    {
        return Err("invalid agent probe budget".into());
    }
    let network_tls = network::prepare(&config.targets)?;
    let mut spool: Spool = load("spool.json", 8388608)?;
    if spool.pending.iter().any(|b| b.node != settings.node) {
        return Err("wrong node".into());
    }
    let epoch = random()?;
    let start = Instant::now();
    let mut next = start;
    let mut retry = start;
    let mut backoff = 2u64;
    let mut round = 0;
    loop {
        let wake = if spool.pending.is_empty() {
            next
        } else {
            next.min(retry)
        };
        tokio::select! {_=stopping(&stop)=>break,_=sleep_until(wake.into())=>{}}
        if Instant::now() >= next {
            next = Instant::now() + Duration::from_secs(30);
            spool.seq = spool.seq.checked_add(1).ok_or("sequence exhausted")?;
            let mut b = Batch {
                node: settings.node.clone(),
                epoch: epoch.clone(),
                seq: spool.seq,
                at: now()?,
                dropped: spool.dropped,
                source: "local-linux".into(),
                provenance: "agent".into(),
                observations: vec![],
            };
            // Dedicated sequential agent. No server scheduler is blocked by procfs.
            let mut values = infrastructure::collect(start).values;
            if values.get("systemd.socket_present") == Some(&Some(1)) {
                let active = tokio::select! {_=stopping(&stop)=>return Ok(()),v=infrastructure::service_active()=>v};
                values.insert("systemd.multi_user_active".into(), active);
            }
            b.at = now()?;
            let snapshot_at = b.at;
            for target in &config.targets {
                if round % (target.interval.as_secs() / 30) == 0 {
                    tokio::select! {_=stopping(&stop)=>return Ok(()),result=probe(&mut b,target,&network_tls)=>result?}
                }
            }
            round += 1;
            let last = b.at;
            b.at = snapshot_at;
            let mut fields: Vec<_> = values.into_iter().collect();
            fields.sort_by_key(|(k, _)| k.starts_with("block.") || k.starts_with("interface."));
            for (name, value) in fields {
                if b.observations.len() >= 256 || name.contains("..") {
                    spool.dropped = spool.dropped.saturating_add(1);
                    continue;
                }
                add(
                    &mut b,
                    name,
                    if value.is_some() {
                        "measured"
                    } else {
                        "unavailable"
                    },
                    value,
                )
            }
            b.at = last;
            b.dropped = spool.dropped;
            if !b.check(now()?) {
                return Err("invalid local sample".into());
            }
            spool.pending.push_back(b);
            spool.trim(&settings, now()?)?;
            spool.persist()?;
        }
        if Instant::now() >= retry && !spool.pending.is_empty() {
            spool.trim(&settings, now()?)?;
            spool.persist()?;
            let Some(b) = spool.pending.front() else {
                continue;
            };
            let success = tokio::select! {_=stopping(&stop)=>break,r=timeout(Duration::from_secs(3),transport::upload(&grant,&tls,b))=>matches!(r,Ok(Ok(())))};
            if success {
                spool.pending.pop_front();
                spool.persist()?;
                backoff = 2;
                retry = Instant::now() + Duration::from_secs(3);
            } else {
                let mut jitter = [0];
                openssl::rand::rand_bytes(&mut jitter)?;
                retry = Instant::now()
                    + Duration::from_millis(backoff * 1000 + u64::from(jitter[0]) * backoff);
                backoff = (backoff * 2).min(120);
            }
        }
    }
    Ok(())
}
fn entry() -> R<()> {
    private()?;
    match std::env::args().skip(1).collect::<Vec<_>>().as_slice() {
        [cmd] if cmd == "keygen" => {
            let _guard = lock("agent.lock")?;
            if std::path::Path::new("agent.key").exists() {
                return Err("existing key".into());
            }
            let key = openssl::pkey::PKey::from_rsa(openssl::rsa::Rsa::generate(2048)?)?;
            save("agent.key", &key.private_key_to_pem_pkcs8()?)?;
            save("agent.pub", &key.public_key_to_pem()?)
        }
        [cmd] if cmd == "run" => tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?
            .block_on(run()),
        [cmd] if cmd == "status" => {
            let s: Spool = load("spool.json", 8388608)?;
            writeln!(
                std::io::stdout(),
                "sequence={} pending={} dropped={}",
                s.seq,
                s.pending.len(),
                s.dropped
            )?;
            Ok(())
        }
        _ => Err("invalid command".into()),
    }
}
fn main() -> ExitCode {
    if entry().is_ok() {
        ExitCode::SUCCESS
    } else {
        let _ = writeln!(
            std::io::stderr(),
            "Agent unavailable. Check command (keygen, run, status), permissions, configuration and certificates."
        );
        ExitCode::FAILURE
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_retention_and_overflow() {
        let c = Settings {
            node: "a".into(),
            ip: "127.0.0.1".into(),
            port: 9443,
            allow_private: true,
            max_batches: 2,
            max_bytes: 131072,
            retention_secs: 60,
        };
        let mut s = Spool::default();
        for i in 1..=3 {
            let mut b = Batch {
                node: "a".into(),
                source: "local-linux".into(),
                provenance: "agent".into(),
                epoch: "a".repeat(64),
                at: i,
                seq: i,
                dropped: 0,
                observations: vec![],
            };
            add(&mut b, "cpu.busy_bp".into(), "measured", Some(0));
            assert!(b.check(i));
            s.pending.push_back(b);
        }
        s.trim(&c, 3).unwrap();
        assert_eq!((s.pending.len(), s.dropped), (2, 1));
        s.trim(&c, 62).unwrap();
        assert_eq!((s.pending.len(), s.dropped), (1, 2));
        let mut b = s.pending[0].clone();
        b.observations.push(b.observations[0].clone());
        assert!(!b.check(62));
    }
}
