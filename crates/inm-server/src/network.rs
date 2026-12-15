use crate::{
    Result,
    transport::{self, Error, Grant, Protocol, Tls},
};
use std::time::{Duration, SystemTime};
use tokio::time::{Instant, timeout};
use toml::Value;

#[derive(Clone, Debug)]
pub struct Target {
    pub name: String,
    pub group: String,
    pub grant: Grant,
    pub interval: Duration,
    pub deadline: Duration,
}
pub fn parse(value: &Value) -> Result<Vec<Target>> {
    let rows = value.as_array().ok_or("targets must be an array")?;
    if rows.len() > 32 {
        return Err("too many targets");
    }
    let mut targets: Vec<Target> = Vec::new();
    for row in rows {
        let t = row.as_table().ok_or("expected target table")?;
        if t.keys().any(|k| {
            !matches!(
                k.as_str(),
                "name"
                    | "group"
                    | "protocol"
                    | "ip"
                    | "port"
                    | "host"
                    | "allow_private"
                    | "interval_secs"
                    | "deadline_secs"
            )
        }) {
            return Err("unknown target field");
        }
        let string = |k: &str| {
            t.get(k)
                .and_then(Value::as_str)
                .ok_or("missing target string")
        };
        let num = |k: &str| {
            t.get(k)
                .and_then(Value::as_integer)
                .and_then(|v| u16::try_from(v).ok())
                .ok_or("invalid target number")
        };
        let name = string("name")?;
        if name.is_empty()
            || name.len() > 32
            || !name
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
            || targets.iter().any(|t| t.name == name)
        {
            return Err("invalid or duplicate target name");
        }
        let group = string("group")?;
        if !matches!(group, "domestic" | "international") {
            return Err("invalid group");
        }
        let private = match t.get("allow_private") {
            None => false,
            Some(v) => v.as_bool().ok_or("invalid private authorization")?,
        };
        let grant = transport::authorize(
            string("protocol")?,
            string("ip")?,
            num("port")?,
            if t.contains_key("host") {
                string("host")?
            } else {
                ""
            },
            private,
        )?;
        let interval = num("interval_secs")?;
        let deadline = num("deadline_secs")?;
        if !(10..=3600).contains(&interval)
            || !(1..=60).contains(&deadline)
            || deadline > interval
            || (grant.protocol() == Protocol::Trace && interval < 300)
        {
            return Err("invalid target timing");
        }
        targets.push(Target {
            name: name.into(),
            group: group.into(),
            grant,
            interval: Duration::from_secs(interval.into()),
            deadline: Duration::from_secs(deadline.into()),
        });
    }
    Ok(targets)
}

#[derive(Debug, PartialEq)]
struct Stats {
    min: u64,
    avg: u64,
    max: u64,
    jitter: Option<u64>,
}
fn stats(times: &[u64]) -> Option<Stats> {
    let n = times.len() as u64;
    Some(Stats {
        min: *times.iter().min()?,
        max: *times.iter().max()?,
        avg: times.iter().sum::<u64>() / n,
        jitter: (n > 1)
            .then(|| times.windows(2).map(|p| p[1].abs_diff(p[0])).sum::<u64>() / (n - 1)),
    })
}

pub fn prepare(targets: &[Target]) -> Result<Tls> {
    targets
        .iter()
        .any(|t| t.grant.protocol() == Protocol::Https)
        .then(transport::tls)
        .transpose()
        .map_err(|_| "TLS initialization failed")
}

impl Target {
    pub async fn measure(&self, ssl: &Tls) -> std::result::Result<(SystemTime, u64), Error> {
        let start = Instant::now();
        let budget = self.deadline - Duration::from_millis(50);
        let mut result = timeout(budget, transport::exchange(&self.grant, ssl.as_ref()))
            .await
            .unwrap_or(Err(Error::Timeout));
        if start.elapsed() >= budget {
            result = Err(Error::Timeout)
        }
        let observed = SystemTime::now();
        let reply = result.as_ref().ok();
        let echo = reply.and_then(|r| r.echo.as_deref());
        let error = if echo == Some(&[]) {
            Some(Error::NoReply)
        } else {
            result.as_ref().err().copied()
        };
        tracing::info!(event="outbound",target=%self.name,group=%self.group,protocol=?self.grant.protocol(),
            ipv6=self.grant.address().is_ipv6(),observed_at=?observed,fresh_secs=(self.interval.as_secs()*2).min(300),
            elapsed_us=start.elapsed().as_micros() as u64,error=?error,echo_us=?echo.and_then(stats),
            lost_of_three=?echo.map(|v|3-v.len()),responding_hops=?reply.and_then(|r|r.hops),
            verified_expiry=?reply.and_then(|r|r.expiry.as_deref()));
        error.map_or(Ok((observed, start.elapsed().as_micros() as u64)), Err)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn latency_and_loss() {
        assert_eq!(stats(&[]), None);
        assert_eq!(stats(&[0]).unwrap().jitter, None);
        assert_eq!(
            stats(&[100, 200, 150]),
            Some(Stats {
                min: 100,
                avg: 150,
                max: 200,
                jitter: Some(75)
            })
        );
    }
    #[test]
    fn target_limits() {
        let file = "targets=[{name='web',group='domestic',protocol='tcp',ip='192.0.2.1',port=443,interval_secs=30,deadline_secs=2}]";
        for (text, ok) in [
            (file.to_owned(), true),
            (file.replace("30", "9"), false),
            (file.replace("443", "0"), false),
            (file.replace("port", "extra"), false),
        ] {
            assert_eq!(
                parse(&text.parse::<toml::Table>().unwrap()["targets"]).is_ok(),
                ok
            );
        }
    }
}
