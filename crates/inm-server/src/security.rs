//! An operator grants one operation on a literal endpoint. No resolver fallback.
use crate::Result;
use std::net::{IpAddr, SocketAddr};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Protocol {
    Tcp,
    Dns,
    Http,
    Https,
    Icmp,
    Trace,
}

#[derive(Debug, Clone)]
pub struct Grant {
    address: SocketAddr,
    host: String,
    protocol: Protocol,
}
impl Grant {
    pub fn address(&self) -> SocketAddr {
        self.address
    }
    pub fn protocol(&self) -> Protocol {
        self.protocol
    }
    pub fn host(&self) -> &str {
        &self.host
    }
}

pub fn authorize(protocol: &str, ip: &str, port: u16, host: &str, private: bool) -> Result<Grant> {
    use Protocol::*;
    let protocol = match protocol {
        "tcp" => Tcp,
        "dns" => Dns,
        "http" => Http,
        "https" => Https,
        "icmp" => Icmp,
        "trace" => Trace,
        _ => return Err("unknown network protocol"),
    };
    let ip = ip
        .parse::<IpAddr>()
        .map_err(|_| "literal address required")?
        .to_canonical();
    let denied = match ip {
        IpAddr::V4(a) => {
            let [x, y, z, _] = a.octets();
            x == 0
                || x >= 224
                || a.is_link_local()
                || (x == 100 && (64..128).contains(&y))
                || (x == 192 && y == 0 && z == 0)
                || a.octets() == [168, 63, 129, 16]
                || (!private && (a.is_private() || a.is_loopback()))
        }
        IpAddr::V6(a) => {
            let [x, y, ..] = a.segments();
            let local = a.is_loopback() || x & 0xfe00 == 0xfc00;
            if local {
                !private || (x == 0xfd00 && y == 0xec2)
            } else {
                !(0x2000..0x4000).contains(&x) || x == 0x2002 || (x == 0x2001 && y == 0)
            }
        }
    };
    if denied {
        return Err("destination denied");
    }
    if matches!(protocol, Icmp | Trace) != (port == 0) {
        return Err("invalid protocol port");
    }
    if matches!(protocol, Dns | Http | Https) {
        if host.len() > 253
            || !host.bytes().any(|b| b.is_ascii_alphabetic())
            || host.split('.').any(|l| {
                l.is_empty()
                    || l.len() > 63
                    || l.starts_with('-')
                    || l.ends_with('-')
                    || !l.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
            })
        {
            return Err("invalid DNS name");
        }
    } else if !host.is_empty() {
        return Err("unexpected hostname");
    }
    Ok(Grant {
        address: SocketAddr::new(ip, port),
        host: host.to_owned(),
        protocol,
    })
}

pub struct PanelGrant {
    pub endpoint: Grant,
    path: String,
}
impl PanelGrant {
    pub fn path(&self) -> &str {
        &self.path
    }
}
pub fn sui(ip: &str, port: u16, host: &str, private: bool) -> Result<PanelGrant> {
    let mut grant = panel(ip, port, host, private, "/apiv2/status")?;
    grant.path.push_str("?r=sbd");
    Ok(grant)
}
pub fn panel(ip: &str, port: u16, host: &str, private: bool, path: &str) -> Result<PanelGrant> {
    if path.len() > 128
        || !path.starts_with('/')
        || !path[1..].split('/').all(|s| {
            !s.is_empty()
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
        })
    {
        return Err("invalid aggregate path");
    }
    Ok(PanelGrant {
        endpoint: authorize("https", ip, port, host, private)?,
        path: path.into(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn explicit_scope() {
        for ip in [
            "::",
            "::ffff:169.254.169.254",
            "fe80::1",
            "fd00:ec2::254",
            "0.0.0.0",
            "100.100.100.200",
            "224.0.0.1",
            "168.63.129.16",
            "localhost",
        ] {
            assert!(authorize("tcp", ip, 80, "", true).is_err(), "{ip}");
        }
        for ip in ["::1", "127.0.0.1", "10.0.0.1"] {
            assert!(authorize("tcp", ip, 80, "", false).is_err());
            assert!(authorize("tcp", ip, 80, "", true).is_ok());
        }
        assert!(authorize("https", "192.0.2.1", 443, "bad\r\nheader", false).is_err());
    }
}
