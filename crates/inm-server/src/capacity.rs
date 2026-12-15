//! Two bounded local samples. Never infer a capacity denominator from demand.
use serde::Deserialize;
use std::{collections::BTreeMap, io::Write};

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Limits {
    cpu_percent: u8,
    memory_percent: u8,
    swap_percent: u8,
    disk_percent: u8,
    network_percent: u8,
    connection_percent: u8,
    interface: Option<String>,
    link_bps: Option<u64>,
    established_limit: Option<u64>,
    pub same_host_panel: bool,
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            cpu_percent: 90,
            memory_percent: 90,
            swap_percent: 80,
            disk_percent: 90,
            network_percent: 85,
            connection_percent: 90,
            interface: None,
            link_bps: None,
            established_limit: None,
            same_host_panel: false,
        }
    }
}
impl Limits {
    pub fn parse(text: &str) -> crate::Result<Self> {
        let c: Self = toml::from_str(text).map_err(|_| "invalid capacity settings")?;
        if [
            c.cpu_percent,
            c.memory_percent,
            c.swap_percent,
            c.disk_percent,
            c.network_percent,
            c.connection_percent,
        ]
        .iter()
        .any(|n| !(1..=100).contains(n))
            || c.interface.is_some() != c.link_bps.is_some()
            || c.link_bps == Some(0)
            || c.established_limit == Some(0)
            || c.interface.as_ref().is_some_and(|s| {
                s.is_empty()
                    || s.len() > 15
                    || !s
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b))
            })
        {
            return Err("invalid threshold, interface or resource budget");
        }
        Ok(c)
    }
}

pub struct Users {
    pub total: Option<u64>,
    pub active: Option<u64>,
    pub online: Option<u64>,
    pub connections: Option<u64>,
    pub core_up: Option<bool>,
}
type Values = BTreeMap<String, Option<u64>>;
fn ratio(n: u64, d: u64) -> Option<u64> {
    (u128::from(n) * 10000)
        .checked_div(d.into())?
        .try_into()
        .ok()
}
pub fn readings(s: &Values, c: &Limits) -> [Option<u64>; 6] {
    let get = |key: &str| s.get(key).copied().flatten();
    let link = c.interface.as_ref().and_then(|name| {
        let rx = get(&format!("interface.{name}.rx_bps"))?;
        let tx = get(&format!("interface.{name}.tx_bps"))?;
        ratio(rx.max(tx), c.link_bps?)
    });
    let connections = c.established_limit.and_then(|limit| {
        ratio(
            get("proc_tcp.v4.established")?.checked_add(get("proc_tcp.v6.established")?)?,
            limit,
        )
    });
    [
        get("cpu.busy_bp"),
        get("memory.used_bp"),
        get("swap.used_bp"),
        get("root.used_bp"),
        link,
        connections,
    ]
}
pub fn report(
    c: &Limits,
    first: &Values,
    last: &Values,
    fresh: bool,
    users: Option<Users>,
    out: &mut impl Write,
) -> std::io::Result<()> {
    if !fresh {
        return writeln!(out, "capacity=insufficient_data reason=stale");
    }
    let a = readings(first, c);
    let b = readings(last, c);
    let mut pressure = 0;
    let mut observed = 0;
    for (i, (resource, limit, advice)) in [
        (
            "cpu",
            c.cpu_percent,
            "profile CPU demand before adding compute",
        ),
        (
            "memory",
            c.memory_percent,
            "review working set and consider more RAM",
        ),
        (
            "swap",
            c.swap_percent,
            "check paging and memory pressure before adding RAM",
        ),
        (
            "disk",
            c.disk_percent,
            "review retention and expand root storage if sustained",
        ),
        (
            "network",
            c.network_percent,
            "verify sustained demand before increasing link capacity",
        ),
        (
            "connections",
            c.connection_percent,
            "review the configured endpoint budget and service limits",
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let (Some(x), Some(y)) = (a[i], b[i]) else {
            writeln!(out, "resource={resource} status=insufficient_data")?;
            continue;
        };
        observed += 1;
        let threshold = u64::from(limit) * 100;
        let status = if x >= threshold && y >= threshold {
            pressure += 1;
            "bottleneck_candidate"
        } else if x.max(y) >= threshold {
            "transient"
        } else {
            "below_threshold"
        };
        writeln!(
            out,
            "resource={resource} first_bp={x} last_bp={y} threshold_bp={threshold} status={status}"
        )?;
        if x.min(y) >= threshold {
            writeln!(out, "recommendation={advice}")?
        }
    }
    if let Some(u) = users.filter(|_| c.same_host_panel) {
        let share = u
            .active
            .zip(u.total)
            .filter(|(active, total)| active <= total)
            .and_then(|(active, total)| ratio(active, total));
        writeln!(
            out,
            "panel_context total={:?} active={:?} active_share_bp={share:?} online={:?} connections={:?} core_up={:?} concurrent_pressure_candidates={pressure}",
            u.total, u.active, u.online, u.connections, u.core_up
        )?;
    } else {
        writeln!(out, "panel_context=unavailable")?
    }
    let status = if pressure > 0 {
        "pressure_observed"
    } else if observed < 6 {
        "insufficient_data"
    } else {
        "no_repeated_pressure"
    };
    writeln!(out, "capacity={status} assessed={observed}/6")
}
#[cfg(test)]
mod tests {
    use super::*;
    fn run(c: &Limits, a: &Values, b: &Values, fresh: bool) -> String {
        let mut out = vec![];
        report(
            c,
            a,
            b,
            fresh,
            Some(Users {
                total: Some(1_000_000),
                active: Some(500_000),
                online: None,
                connections: None,
                core_up: None,
            }),
            &mut out,
        )
        .unwrap();
        String::from_utf8(out).unwrap()
    }
    #[test]
    fn users_alone_never_imply_pressure() {
        let c = Limits::parse("same_host_panel=true").unwrap();
        let data = Values::new();
        let s = run(&c, &data, &data, true);
        assert!(
            s.contains("active_share_bp=Some(5000)") && s.contains("capacity=insufficient_data")
        );
        assert!(!s.contains("recommendation="));
        assert!(run(&Limits::default(), &data, &data, true).contains("panel_context=unavailable"));
    }
    #[test]
    fn paired_evidence_and_denominators() {
        let c =
            Limits::parse("interface='eth0'\nlink_bps=1000\nestablished_limit=10\ncpu_percent=70")
                .unwrap();
        let mut a = Values::new();
        for (k, v) in [
            ("cpu.busy_bp", 7000),
            ("memory.used_bp", 9300),
            ("swap.used_bp", 8000),
            ("root.used_bp", 9000),
            ("interface.eth0.rx_bps", 900),
            ("interface.eth0.tx_bps", 0),
            ("proc_tcp.v4.established", 9),
            ("proc_tcp.v6.established", 0),
        ] {
            a.insert(k.into(), Some(v));
        }
        assert_eq!(run(&c, &a, &a, true).matches("recommendation=").count(), 6);
        let mut b = a.clone();
        b.insert("cpu.busy_bp".into(), Some(0));
        b.remove("proc_tcp.v6.established");
        let s = run(&c, &a, &b, true);
        assert!(
            s.contains("status=transient") && s.contains("connections status=insufficient_data")
        );
        assert!(!run(&c, &a, &a, false).contains("recommendation"));
    }
    #[test]
    fn strict_limits() {
        for bad in [
            "link_bps=0",
            "interface='lo'",
            "cpu_percent=0",
            "swap_percent=101",
            "unknown=1",
            "established_limit=0",
        ] {
            assert!(Limits::parse(bad).is_err());
        }
    }
}
