//! Strict aggregate-only readers. A credential is supplied once via stdin.
use crate::{Result, transport};
use serde::Deserialize;
use std::io::{IsTerminal, Read};

#[derive(Debug, Default, Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct ProtocolCounts {
    pub vless: Option<u64>,
    pub vmess: Option<u64>,
    pub trojan: Option<u64>,
    pub shadowsocks: Option<u64>,
}
#[derive(Debug, Default, Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct Aggregate {
    pub protocol_inbounds: Option<ProtocolCounts>,
    pub panel_version: Option<[u16; 3]>,
    pub core_version: Option<[u16; 3]>,
    pub total: Option<u64>,
    pub active: Option<u64>,
    pub disabled: Option<u64>,
    pub expired: Option<u64>,
    pub online: Option<u64>,
    pub seen_2m: Option<u64>,
    pub reported_online: Option<u64>,
    pub online_nodes: Option<u64>,
    pub seen_24h: Option<u64>,
    pub incoming_bytes: Option<u64>,
    pub outgoing_bytes: Option<u64>,
    pub connections: Option<u64>,
    pub inbounds: Option<u64>,
    pub core_up: Option<bool>,
    pub healthy_nodes: Option<u64>,
}
trait Reader {
    fn normalize(&self, bytes: &[u8]) -> Result<Aggregate>;
}
struct Marzban;
struct Generic;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct System {
    version: String,
    total_user: u64,
    users_active: u64,
    users_disabled: u64,
    users_expired: u64,
    online_users: u64,
    incoming_bandwidth: u64,
    outgoing_bandwidth: u64,
    #[serde(rename = "mem_total")]
    _mem_total: Option<f64>,
    #[serde(rename = "mem_used")]
    _mem_used: Option<f64>,
    #[serde(rename = "cpu_cores")]
    _cpu_cores: Option<f64>,
    #[serde(rename = "cpu_usage")]
    _cpu_usage: Option<f64>,
    #[serde(rename = "users_on_hold")]
    _users_on_hold: Option<f64>,
    #[serde(rename = "users_limited")]
    _users_limited: Option<f64>,
    #[serde(rename = "incoming_bandwidth_speed")]
    _incoming_bandwidth_speed: Option<f64>,
    #[serde(rename = "outgoing_bandwidth_speed")]
    _outgoing_bandwidth_speed: Option<f64>,
}
impl Reader for Marzban {
    fn normalize(&self, bytes: &[u8]) -> Result<Aggregate> {
        let row: System = serde_json::from_slice(bytes).map_err(|_| "invalid aggregate")?;
        if row.version != "0.8.4" {
            return Err("unsupported panel version");
        }
        Ok(Aggregate {
            panel_version: Some([0, 8, 4]),
            total: Some(row.total_user),
            active: Some(row.users_active),
            disabled: Some(row.users_disabled),
            expired: Some(row.users_expired),
            seen_24h: Some(row.online_users),
            incoming_bytes: Some(row.incoming_bandwidth),
            outgoing_bytes: Some(row.outgoing_bandwidth),
            ..Default::default()
        })
    }
}
impl Reader for Generic {
    fn normalize(&self, bytes: &[u8]) -> Result<Aggregate> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Summary {
            schema: u8,
            aggregate: Aggregate,
        }
        let row: Summary = serde_json::from_slice(bytes).map_err(|_| "invalid aggregate")?;
        if row.schema != 1 {
            return Err("unsupported aggregate version");
        }
        Ok(row.aggregate)
    }
}

struct Pasarguard;
struct Marzneshin;
struct Remnawave;

impl Reader for Pasarguard {
    fn normalize(&self, bytes: &[u8]) -> Result<Aggregate> {
        let row: serde_json::Value =
            serde_json::from_slice(bytes).map_err(|_| "invalid response")?;
        let known = [
            "version",
            "uptime_seconds",
            "mem_total",
            "mem_used",
            "disk_total",
            "disk_used",
            "cpu_cores",
            "cpu_usage",
            "total_user",
            "online_users",
            "active_users",
            "on_hold_users",
            "disabled_users",
            "expired_users",
            "limited_users",
            "incoming_bandwidth",
            "outgoing_bandwidth",
        ];
        if row["version"] != "5.6.0"
            || !row
                .as_object()
                .is_some_and(|o| o.keys().all(|k| known.contains(&k.as_str())))
        {
            return Err("unknown Pasarguard schema");
        }
        let count = |key: &str| row[key].as_u64().ok_or("missing count");
        Ok(Aggregate {
            panel_version: Some([5, 6, 0]),
            total: Some(count("total_user")?),
            active: Some(count("active_users")?),
            disabled: Some(count("disabled_users")?),
            expired: Some(count("expired_users")?),
            seen_2m: Some(count("online_users")?),
            ..Default::default()
        })
    }
}
impl Reader for Marzneshin {
    fn normalize(&self, bytes: &[u8]) -> Result<Aggregate> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Stats {
            total: u64,
            active: u64,
            expired: u64,
            online: u64,
            #[serde(rename = "on_hold")]
            _hold: u64,
            #[serde(rename = "limited")]
            _limited: u64,
        }
        let s: Stats = serde_json::from_slice(bytes).map_err(|_| "unsupported user summary")?;
        Ok(Aggregate {
            total: Some(s.total),
            active: Some(s.active),
            expired: Some(s.expired),
            reported_online: Some(s.online),
            ..Default::default()
        })
    }
}
impl Reader for Remnawave {
    fn normalize(&self, bytes: &[u8]) -> Result<Aggregate> {
        let v: serde_json::Value = serde_json::from_slice(bytes).map_err(|_| "invalid summary")?;
        let s = &v["response"];
        let counts = &s["users"]["statusCounts"];
        let count = |key: &str| counts[key].as_u64().ok_or("invalid status");
        if !s.as_object().is_some_and(|o| {
            o.keys().all(|k| {
                matches!(
                    k.as_str(),
                    "users" | "cpu" | "memory" | "uptime" | "timestamp" | "onlineStats" | "nodes"
                )
            })
        }) {
            return Err("unknown statistics schema");
        }
        Ok(Aggregate {
            total: Some(s["users"]["totalUsers"].as_u64().ok_or("missing total")?),
            active: Some(count("ACTIVE")?),
            expired: Some(count("EXPIRED")?),
            disabled: Some(count("DISABLED")?),
            online: Some(
                s["onlineStats"]["onlineNow"]
                    .as_u64()
                    .ok_or("missing online")?,
            ),
            online_nodes: s["nodes"]["totalOnline"].as_u64(),
            ..Default::default()
        })
    }
}

struct ThreeX;
struct SingBox;
impl Reader for ThreeX {
    fn normalize(&self, bytes: &[u8]) -> Result<Aggregate> {
        let response: serde_json::Value =
            serde_json::from_slice(bytes).map_err(|_| "invalid status")?;
        let data = &response["obj"];
        if response["success"] != true || data["panelVersion"] != "3.12.0" {
            return Err("unexpected 3X-UI version");
        }
        let core = &data["xray"];
        let running = match core["state"].as_str() {
            Some("running") => true,
            Some("stop" | "error") => false,
            _ => return Err("unknown Xray state"),
        };
        let version = core["version"].as_str().and_then(|v| {
            let mut parts = v.split('.');
            let result = [
                parts.next()?.parse().ok()?,
                parts.next()?.parse().ok()?,
                parts.next()?.parse().ok()?,
            ];
            parts.next().is_none().then_some(result)
        });
        Ok(Aggregate {
            panel_version: Some([3, 12, 0]),
            core_up: Some(running),
            core_version: version,
            ..Default::default()
        })
    }
}
impl Reader for SingBox {
    fn normalize(&self, bytes: &[u8]) -> Result<Aggregate> {
        let response: serde_json::Value =
            serde_json::from_slice(bytes).map_err(|_| "invalid status")?;
        if response["success"] != true {
            return Err("status failed");
        }
        let data = &response["obj"]["sbd"];
        let running = data["running"].as_bool().ok_or("missing core state")?;
        let maintenance = data["maintenance"]
            .as_bool()
            .ok_or("missing maintenance flag")?;
        Ok(Aggregate {
            core_up: (!maintenance).then_some(running),
            ..Default::default()
        })
    }
}

pub fn fetch(path: &str) -> Result<Aggregate> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Settings {
        adapter: String,
        ip: String,
        host: String,
        port: u16,
        allow_private: bool,
        path: Option<String>,
    }
    let text = crate::config::read_text(path.as_ref())?;
    let cfg: Settings = toml::from_str(&text).map_err(|_| "invalid panel settings")?;
    let (reader, path): (&dyn Reader, &str) = match (cfg.adapter.as_str(), cfg.path.as_deref()) {
        ("3x-ui-3.12.0", None) => (&ThreeX, "/panel/api/server/status"),
        ("s-ui-1.6.11", None) => (&SingBox, "/apiv2/status"),
        ("pasarguard-5.6.0", None) => (&Pasarguard, "/api/system"),
        ("marzneshin-0.1.0", None) => (&Marzneshin, "/api/system/stats/users"),
        ("remnawave-3.4.11", None) => (&Remnawave, "/api/system/stats"),
        ("marzban-0.8.4", None) => (&Marzban, "/api/system"),
        ("aggregate-v1", Some(path)) => (&Generic, path),
        _ => return Err("unsupported adapter or path"),
    };
    let grant = if cfg.adapter == "s-ui-1.6.11" {
        transport::approve_sui(&cfg.ip, cfg.port, &cfg.host, cfg.allow_private)?
    } else {
        transport::approve_panel(&cfg.ip, cfg.port, &cfg.host, cfg.allow_private, path)?
    };
    if std::io::stdin().is_terminal() {
        return Err("supply bearer token via private stdin");
    }
    let mut input = String::new();
    std::io::stdin()
        .take(4097)
        .read_to_string(&mut input)
        .map_err(|_| "credential unavailable")?;
    let token = input.trim_end_matches(['\r', '\n']);
    if token.is_empty()
        || input.len() > 4096
        || !token
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-._~+/=".contains(&b))
    {
        return Err("invalid credential input");
    }
    let tls = transport::tls().map_err(|_| "TLS unavailable")?;
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| "runtime unavailable")?;
    let body = rt
        .block_on(async {
            tokio::time::timeout(
                std::time::Duration::from_secs(8),
                transport::read_panel(&grant, token, &tls),
            )
            .await
        })
        .map_err(|_| "panel timeout")?
        .map_err(|_| "panel unavailable")?;
    reader.normalize(&body)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn three_stats_contracts() {
        let r=Pasarguard.normalize(br#"{"version":"5.6.0","total_user":8,"active_users":4,"expired_users":0,"online_users":2,"disabled_users":1}"#).unwrap();
        assert_eq!((r.total, r.online, r.seen_2m), (Some(8), None, Some(2)));
        let r = Marzneshin
            .normalize(br#"{"total":5,"active":4,"expired":0,"online":3,"limited":0,"on_hold":0}"#)
            .unwrap();
        assert_eq!((r.reported_online, r.online), (Some(3), None));
        let r=Remnawave.normalize(br#"{"response":{"users":{"totalUsers":7,"statusCounts":{"ACTIVE":5,"DISABLED":1,"EXPIRED":0,"LIMITED":1}},"onlineStats":{"onlineNow":3},"nodes":{"totalOnline":1}}}"#).unwrap();
        assert_eq!(
            (r.total, r.online, r.online_nodes),
            (Some(7), Some(3), Some(1))
        );
        for reader in [&Remnawave as &dyn Reader, &Pasarguard, &Marzneshin] {
            assert!(reader.normalize(br#"{"users":[]}"#).is_err());
        }
    }
    #[test]
    fn core_summaries_only() {
        let x=ThreeX.normalize(br#"{"success":true,"obj":{"panelVersion":"3.12.0","xray":{"state":"running","version":"25.1.1"}}}"#).unwrap();
        assert_eq!(
            (x.core_up, x.core_version, x.online),
            (Some(true), Some([25, 1, 1]), None)
        );
        assert!(
            ThreeX
                .normalize(br#"{"success":true,"obj":{"panelVersion":"3.12.1"}}"#)
                .is_err()
        );
        let b = SingBox
            .normalize(br#"{"success":true,"obj":{"sbd":{"running":false,"maintenance":true}}}"#)
            .unwrap();
        assert!(b.core_up.is_none());
        assert_eq!(
            SingBox
                .normalize(
                    br#"{"success":true,"obj":{"sbd":{"running":false,"maintenance":false}}}"#
                )
                .unwrap()
                .core_up,
            Some(false)
        );
        assert!(SingBox.normalize(br#"{"success":false}"#).is_err());
    }
    #[test]
    fn aggregate_only() {
        let fixture = r#"{"version":"0.8.4","total_user":12,"users_active":7,"users_disabled":1,"users_expired":2,"online_users":4,"incoming_bandwidth":0,"outgoing_bandwidth":42,"cpu_usage":1.5}"#;
        let row = Marzban.normalize(fixture.as_bytes()).unwrap();
        assert_eq!(
            (row.active, row.seen_24h, row.online, row.incoming_bytes),
            (Some(7), Some(4), None, Some(0))
        );
        assert!(
            Marzban
                .normalize(fixture.replace("0.8.4", "0.9.0").as_bytes())
                .is_err()
        );
        assert!(
            Marzban
                .normalize(fixture.replace("cpu_usage", "uuid").as_bytes())
                .is_err()
        );
        assert!(
            Generic
                .normalize(br#"{"schema":1,"aggregate":{"users":[]}}"#)
                .is_err()
        );
        assert_eq!(
            Generic
                .normalize(br#"{"schema":1,"aggregate":{"total":0}}"#)
                .unwrap()
                .total,
            Some(0)
        );
    }
}
