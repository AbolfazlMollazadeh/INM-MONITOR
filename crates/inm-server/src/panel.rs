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
        ("marzban-0.8.4", None) => (&Marzban, "/api/system"),
        ("aggregate-v1", Some(path)) => (&Generic, path),
        _ => return Err("unsupported adapter or path"),
    };
    let grant = transport::approve_panel(&cfg.ip, cfg.port, &cfg.host, cfg.allow_private, path)?;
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
