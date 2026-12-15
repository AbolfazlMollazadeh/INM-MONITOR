//! Evaluate operator-correlated pairs of local outbound observations.
//! The caller supplies one comparable cohort. Never infer inbound reachability.
use crate::Result;
use std::io::Write;
use toml::{Table, Value};

#[derive(Debug)]
struct Pair<'a> {
    target: &'a str,
    observer: &'a str,
    path: &'a str,
    operator: &'a str,
    group: &'a str,
    protocol: &'a str,
    previous: &'a str,
    current: &'a str,
    at: u64,
    interval: u64,
    baseline: bool,
    controlled: bool,
}
impl<'a> Pair<'a> {
    fn parse(t: &'a Table) -> Result<Self> {
        let id = |k: &str| {
            t.get(k)
                .and_then(Value::as_str)
                .filter(|v| {
                    !v.is_empty()
                        && v.len() <= 48
                        && v.bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
                })
                .ok_or("invalid evidence field")
        };
        let num = |k: &str| {
            t.get(k)
                .and_then(Value::as_integer)
                .and_then(|v| u64::try_from(v).ok())
                .ok_or("invalid evidence number")
        };
        let p = Self {
            target: id("target")?,
            observer: id("observer")?,
            path: id("path")?,
            operator: id("operator")?,
            group: id("group")?,
            protocol: id("protocol")?,
            previous: id("previous")?,
            current: id("current")?,
            at: num("at")?,
            interval: num("interval")?,
            baseline: t
                .get("baseline")
                .and_then(Value::as_bool)
                .ok_or("missing baseline flag")?,
            controlled: t
                .get("controlled")
                .and_then(Value::as_bool)
                .ok_or("missing controls flag")?,
        };
        if t.len() != 12
            || !(1..=300).contains(&p.interval)
            || p.at < p.interval
            || !matches!(p.group, "domestic" | "international")
            || !matches!(
                p.protocol,
                "dns" | "tcp" | "http" | "https" | "icmp" | "trace" | "throughput"
            )
            || [p.previous, p.current].iter().any(|v| !match *v {
                "ok" | "missing" => true,
                "failed" => matches!(p.protocol, "tcp" | "http" | "https" | "dns" | "icmp"),
                "tls" => p.protocol == "https",
                "route_change" => p.protocol == "trace",
                "slow" => p.protocol == "throughput",
                _ => false,
            })
        {
            return Err("inconsistent evidence");
        }
        Ok(p)
    }
    fn clean(&self) -> bool {
        self.current == "ok" && self.previous == "ok" && self.controlled
    }
    fn repeated(&self) -> bool {
        self.controlled && self.current == self.previous && matches!(self.current, "failed" | "tls")
    }
    fn comparable(&self, q: &Self) -> bool {
        self.at.abs_diff(q.at) <= self.interval.min(q.interval) && self.interval == q.interval
    }
    fn independent(&self, q: &Self) -> bool {
        self.path != q.path
            && self.operator != q.operator
            && self.path != "unknown"
            && q.path != "unknown"
            && self.operator != "unknown"
            && q.operator != "unknown"
    }
}
pub fn evaluate(text: &str, now: u64, out: &mut impl Write) -> Result<()> {
    let t = text.parse::<Table>().map_err(|_| "invalid evidence TOML")?;
    evaluate_table(&t, now, out)
}
pub fn evaluate_table(t: &Table, now: u64, out: &mut impl Write) -> Result<()> {
    let rows = t
        .get("evidence")
        .and_then(Value::as_array)
        .filter(|a| a.len() <= 48 && t.len() == 1)
        .ok_or("expected up to 48 evidence pairs")?;
    let mut live = Vec::new();
    for row in rows {
        let p = Pair::parse(row.as_table().ok_or("invalid evidence row")?)?;
        let Some(age) = now.checked_sub(p.at) else {
            return Err("future evidence");
        };
        if age + p.interval > (2 * p.interval).min(300) {
            writeln!(
                out,
                "target={} evidence=stale at={} confidence=insufficient",
                p.target, p.at
            )
            .map_err(|_| "output unavailable")?;
        } else {
            if live.iter().any(|q: &Pair| {
                q.target == p.target
                    && q.observer == p.observer
                    && q.protocol == p.protocol
                    && q.path == p.path
            }) {
                return Err("duplicate evidence series");
            }
            live.push(p)
        }
    }
    if live.is_empty() {
        writeln!(out, "confidence=insufficient").map_err(|_| "output unavailable")?
    }
    for (index, pair) in live.iter().enumerate() {
        writeln!(out, "series={index} {pair:?}").map_err(|_| "output unavailable")?;
    }
    for p in &live {
        let peers: Vec<_> = live.iter().filter(|q| p.comparable(q)).collect();
        let same = |q: &&&Pair| p.observer == q.observer && p.protocol == q.protocol;
        let other = peers.iter().filter(same).find(|q| {
            q.target != p.target && p.independent(q) && q.repeated() && q.group == p.group
        });
        let control = peers
            .iter()
            .filter(same)
            .find(|q| q.clean() && p.independent(q) && q.target != p.target);
        let opposite = peers
            .iter()
            .filter(same)
            .find(|q| q.clean() && q.group != p.group && p.independent(q) && q.target != p.target);
        let broad = peers.iter().filter(same).find(|q| {
            q.repeated() && q.group != p.group && p.independent(q) && q.target != p.target
        });
        let protocol_control = peers.iter().find(|q| {
            q.observer == p.observer
                && q.target == p.target
                && q.protocol != p.protocol
                && q.clean()
                && !matches!(q.protocol, "trace" | "icmp")
        });
        let contradiction: Vec<_> = peers
            .iter()
            .filter(same)
            .filter(|q| q.target == p.target && q.current == "ok" && q.path != p.path)
            .map(|q| q.path)
            .collect();
        let corroboration = peers.iter().find(|q| {
            q.observer != p.observer
                && q.observer != "unknown"
                && p.observer != "unknown"
                && q.path != p.path
                && q.path != "unknown"
                && p.path != "unknown"
                && q.target == p.target
                && q.protocol == p.protocol
                && q.baseline
                && q.repeated()
                && peers.iter().any(|r| {
                    r.observer == q.observer
                        && r.protocol == q.protocol
                        && r.target != q.target
                        && r.clean()
                        && q.independent(r)
                })
        });
        let mut findings = Vec::new();
        if p.current == "missing"
            || p.previous == "missing"
            || !p.controlled
            || p.observer == "unknown"
            || !contradiction.is_empty()
        {
            findings.push(("insufficient_evidence", "insufficient"));
        } else if p.current == "ok" {
            findings.push((
                if p.previous == "ok" {
                    "observed_success"
                } else {
                    "recovery_observed"
                },
                "low",
            ));
        } else if p.current == "route_change" || p.current == "slow" {
            if p.previous == p.current && p.baseline && control.is_some() {
                findings.push((
                    if p.current == "slow" {
                        "suspected_throttling"
                    } else {
                        "routing_anomaly"
                    },
                    "moderate",
                ));
            } else {
                findings.push(("insufficient_evidence", "insufficient"))
            }
        } else {
            let kind = match (p.protocol, p.current) {
                ("dns", _) => "dns_anomaly",
                ("tcp", _) => "tcp_anomaly",
                (_, "tls") => "tls_handshake_anomaly",
                ("icmp", _) => "echo_failure",
                _ => "application_failure",
            };
            findings.push((kind, "low"));
            if p.repeated()
                && p.protocol != "icmp"
                && p.path != "unknown"
                && p.operator != "unknown"
            {
                if control.is_some() {
                    findings.push(("destination_specific_failure", "moderate"))
                }
                if protocol_control.is_some() && p.baseline {
                    findings.push(("protocol_specific_degradation", "moderate"))
                }
                if corroboration.is_some()
                    && control.is_some()
                    && p.baseline
                    && p.current == "failed"
                    && p.protocol == "tcp"
                    && p.target.parse::<std::net::Ipv4Addr>().is_ok()
                    && !peers.iter().any(|q| {
                        q.target == p.target && q.protocol == p.protocol && q.current == "ok"
                    })
                {
                    findings.push(("suspected_address_restriction", "moderate"))
                }
                if other.zip(opposite).is_some_and(|(o, c)| o.independent(c)) {
                    findings.push((
                        if p.group == "domestic" {
                            "domestic_degradation"
                        } else {
                            "international_degradation"
                        },
                        "moderate",
                    ))
                }
                if broad.is_some() && !peers.iter().filter(same).any(|q| q.current == "ok") {
                    findings.push(("general_outbound_failure", "moderate"))
                }
            }
        }
        let supporting: Vec<_> = live
            .iter()
            .enumerate()
            .filter(|(_, q)| {
                p.comparable(q) && q.controlled && q.current != "missing" && q.previous != "missing"
            })
            .map(|(i, _)| i)
            .collect();
        for (kind, confidence) in findings {
            writeln!(out,"direction=outbound kind={kind} confidence={confidence} evidence={p:?} comparison_set={supporting:?} contradictory_paths={contradiction:?} alternatives=service,local_load,configuration,transit").map_err(|_|"output unavailable")?;
        }
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    fn row(name: &str, group: &str, state: &str) -> String {
        format!(
            "[[evidence]]\ntarget='{name}'\nobserver='local'\noperator='{name}'\npath='{name}'\ngroup='{group}'\nprotocol='tcp'\nprevious='failed'\ncurrent='{state}'\nat=100\ninterval=30\nbaseline=true\ncontrolled=true\n"
        )
    }
    fn run(s: &str, now: u64) -> String {
        let mut out = vec![];
        evaluate(s, now, &mut out).unwrap();
        String::from_utf8(out).unwrap()
    }
    #[test]
    fn independent_controls() {
        let a = row("a", "domestic", "failed");
        let b = row("b", "domestic", "failed");
        let c = row("c", "international", "ok").replace("previous='failed'", "previous='ok'");
        assert!(!run(&a, 100).contains("restriction"));
        let all = format!("{a}{b}{c}");
        assert!(run(&all, 100).contains("domestic_degradation"));
        assert!(!run(&all.replace("path='b'", "path='a'"), 100).contains("domestic_degradation"));
        assert!(run(&all, 131).contains("stale"));
        assert!(run(&row("x", "domestic", "ok"), 101).contains("recovery_observed"));
        assert!(run(&row("x", "domestic", "missing"), 101).contains("insufficient"));
    }

    #[test]
    fn corroboration_and_alternatives() {
        let a = row("192.0.2.2", "domestic", "failed");
        let c = row("control", "domestic", "ok").replace("previous='failed'", "previous='ok'");
        let local = format!("{a}{c}");
        let remote = local
            .replace("local", "remote")
            .replace("path='192.0.2.2'", "path='via2'");
        assert!(run(&format!("{local}{remote}"), 100).contains("suspected_address_restriction"));
        assert!(!run(&local, 100).contains("suspected_address_restriction"));
        assert!(
            run(
                &local.replace("tcp", "throughput").replace("failed", "slow"),
                100
            )
            .contains("suspected_throttling")
        );
        assert!(
            run(
                &local
                    .replace("tcp", "trace")
                    .replace("failed", "route_change"),
                100
            )
            .contains("routing_anomaly")
        );
        assert!(
            run(
                &format!("{a}{}", row("outside", "international", "failed")),
                100
            )
            .contains("general_outbound_failure")
        );
        assert!(
            run(&a.replace("tcp", "https").replace("failed", "tls"), 100)
                .contains("tls_handshake_anomaly")
        );
        assert!(run(&a.replace("tcp", "dns"), 100).contains("dns_anomaly"));
    }
}
