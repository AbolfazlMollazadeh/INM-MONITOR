//! Narrow pinned transports. DNS replies and redirects never authorize a connection.
pub use crate::security::{Grant, Protocol, authorize};
pub type Tls = Option<SslConnector>;
use openssl::{
    asn1::Asn1Time,
    ssl::{SslConnector, SslMethod, SslVersion},
};
use std::{pin::Pin, process::Stdio};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    net::{TcpStream, UdpSocket},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    Connect,
    Timeout,
    Protocol,
    Dns,
    Tls,
    Http(u16),
    Limit,
    Unsupported,
    NoReply,
    Local,
}
type Result<T> = std::result::Result<T, Error>;
#[derive(Default, Debug)]
pub struct Reply {
    pub expiry: Option<String>,
    pub expiry_unix: Option<u64>,
    pub hops: Option<usize>,
    pub echo: Option<Vec<u64>>,
}
pub fn tls() -> Result<SslConnector> {
    let mut b = SslConnector::builder(SslMethod::tls_client()).map_err(|_| Error::Tls)?;
    b.set_min_proto_version(Some(SslVersion::TLS1_2))
        .map_err(|_| Error::Tls)?;
    Ok(b.build())
}
pub async fn exchange(g: &Grant, ssl: Option<&SslConnector>) -> Result<Reply> {
    use Protocol::*;
    let mut report = Reply::default();
    match g.protocol() {
        Icmp | Trace => return diagnostic(g).await,
        Dns => dns(g).await?,
        Tcp | Http | Https => {
            let socket = TcpStream::connect(g.address())
                .await
                .map_err(|_| Error::Connect)?;
            if socket.peer_addr().ok() != Some(g.address()) {
                return Err(Error::Connect);
            }
            if g.protocol() == Https {
                let cfg = ssl.ok_or(Error::Tls)?.configure().map_err(|_| Error::Tls)?;
                let ssl = cfg.into_ssl(g.host()).map_err(|_| Error::Tls)?;
                let mut stream =
                    tokio_openssl::SslStream::new(ssl, socket).map_err(|_| Error::Tls)?;
                Pin::new(&mut stream)
                    .connect()
                    .await
                    .map_err(|_| Error::Tls)?;
                let cert = stream.ssl().peer_certificate().ok_or(Error::Tls)?;
                let now = Asn1Time::days_from_now(0).map_err(|_| Error::Tls)?;
                if cert.not_before() > now || cert.not_after() <= now {
                    return Err(Error::Tls);
                }
                report.expiry = Some(cert.not_after().to_string());
                let epoch = Asn1Time::from_unix(0).map_err(|_| Error::Tls)?;
                let diff = epoch.diff(cert.not_after()).map_err(|_| Error::Tls)?;
                report.expiry_unix = (i64::from(diff.days) * 86400 + i64::from(diff.secs))
                    .try_into()
                    .ok();
                http(stream, g).await?;
            } else if g.protocol() == Http {
                http(socket, g).await?
            }
        }
    }
    Ok(report)
}
async fn http(mut stream: impl AsyncRead + AsyncWrite + Unpin, g: &Grant) -> Result<()> {
    let request = format!(
        "HEAD / HTTP/1.1\r\nHost: {}:{}\r\nConnection: close\r\n\r\n",
        g.host(),
        g.address().port()
    );
    stream
        .write_all(request.as_bytes())
        .await
        .map_err(|_| Error::Protocol)?;
    let mut buf = [0; 8192];
    let mut used = 0;
    loop {
        if used == buf.len() {
            return Err(Error::Limit);
        }
        let n = stream
            .read(&mut buf[used..])
            .await
            .map_err(|_| Error::Protocol)?;
        if n == 0 {
            return Err(Error::Protocol);
        }
        used += n;
        if buf[..used].windows(4).any(|s| s == b"\r\n\r\n") {
            break;
        }
    }
    let status = std::str::from_utf8(&buf[..12]).map_err(|_| Error::Protocol)?;
    if !matches!(&buf[..9], b"HTTP/1.1 " | b"HTTP/1.0 ") || !matches!(buf[12], b' ' | b'\r') {
        return Err(Error::Protocol);
    }
    let code = status[9..].parse().map_err(|_| Error::Protocol)?;
    if (200..300).contains(&code) {
        Ok(())
    } else {
        Err(Error::Http(code))
    }
}

// One standard A question. Require the echoed question and a direct IN A
// answer for that exact owner. Unsupported encodings fail closed.
async fn dns(g: &Grant) -> Result<()> {
    let bind = if g.address().is_ipv4() {
        "0.0.0.0:0"
    } else {
        "[::]:0"
    };
    let socket = UdpSocket::bind(bind).await.map_err(|_| Error::Local)?;
    socket
        .connect(g.address())
        .await
        .map_err(|_| Error::Connect)?;
    let mut q = vec![0, 0, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0];
    openssl::rand::rand_bytes(&mut q[..2]).map_err(|_| Error::Local)?;
    for l in g.host().split('.') {
        q.push(l.len() as u8);
        q.extend(l.as_bytes())
    }
    q.extend([0, 0, 1, 0, 1]);
    socket.send(&q).await.map_err(|_| Error::Connect)?;
    let mut buf = [0u8; 513];
    let n = socket.recv(&mut buf).await.map_err(|_| Error::Dns)?;
    let b = &buf[..n];
    if n > 512 {
        return Err(Error::Limit);
    }
    if n < q.len() + 16
        || b[..2] != q[..2]
        || b[2] & 0xfa != 0x80
        || b[3] & 15 != 0
        || b[4..6] != [0, 1]
        || b[6..8] == [0, 0]
        || b[12..q.len()] != q[12..]
    {
        return Err(Error::Dns);
    }
    let a = &b[q.len()..];
    if a[..6] != [192, 12, 0, 1, 0, 1] || a[10..12] != [0, 4] {
        return Err(Error::Dns);
    }
    Ok(())
}

async fn diagnostic(g: &Grant) -> Result<Reply> {
    let trace = g.protocol() == Protocol::Trace;
    let mut cmd = tokio::process::Command::new(if trace {
        "/usr/bin/traceroute"
    } else {
        "/usr/bin/ping"
    });
    cmd.env_clear()
        .env("LC_ALL", "C")
        .arg(if g.address().is_ipv4() { "-4" } else { "-6" });
    if trace {
        cmd.args(["-n", "-I", "-q", "1", "-m", "12", "-w", "1"]);
    } else {
        cmd.args(["-n", "-c", "3", "-i", "1", "-W", "1", "-w", "5"]);
    }
    let mut child = cmd
        .arg(g.address().ip().to_string())
        .kill_on_drop(true)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|_| Error::Unsupported)?;
    let mut bytes = Vec::new();
    child
        .stdout
        .take()
        .ok_or(Error::Local)?
        .take(8193)
        .read_to_end(&mut bytes)
        .await
        .map_err(|_| Error::Local)?;
    if bytes.len() > 8192 {
        return Err(Error::Limit);
    }
    let status = child.wait().await.map_err(|_| Error::Local)?;
    let text = std::str::from_utf8(&bytes).map_err(|_| Error::Protocol)?;
    if trace {
        if !status.success() {
            return Err(Error::Unsupported);
        }
        let hops = text
            .lines()
            .filter(|l| {
                l.split_whitespace()
                    .nth(1)
                    .is_some_and(|s| s.parse::<std::net::IpAddr>().is_ok())
            })
            .count();
        if hops == 0 {
            return Err(Error::NoReply);
        }
        return Ok(Reply {
            hops: Some(hops),
            ..Default::default()
        });
    }
    if !matches!(status.code(), Some(0 | 1)) {
        return Err(Error::Unsupported);
    }
    Ok(Reply {
        echo: Some(echo(text)?),
        ..Default::default()
    })
}
fn echo(text: &str) -> Result<Vec<u64>> {
    let summary = text
        .lines()
        .find(|l| l.starts_with("3 packets transmitted, "))
        .ok_or(Error::Protocol)?;
    let received = summary
        .split_whitespace()
        .nth(3)
        .and_then(|v| v.parse::<usize>().ok())
        .ok_or(Error::Protocol)?;
    let times: Vec<_> = text
        .lines()
        .filter(|l| l.contains("icmp_seq=") && !l.contains("DUP!"))
        .filter_map(|l| {
            l.split_whitespace()
                .find_map(|v| v.strip_prefix("time=")?.parse::<f64>().ok())
        })
        .filter(|v| v.is_finite() && *v >= 0.)
        .map(|v| (v * 1000.).round() as u64)
        .collect();
    if times.len() != received || received > 3 {
        return Err(Error::Protocol);
    }
    Ok(times)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::net::TcpListener;
    #[test]
    fn ping_summary() {
        assert_eq!(echo("64 bytes from test: icmp_seq=1 ttl=64 time=1.500 ms\n3 packets transmitted, 1 received, 66% packet loss").unwrap(),[1500]);
        assert!(echo("2 packets transmitted, 0 received").is_err());
        assert_eq!(echo("3 packets transmitted, 0 received").unwrap().len(), 0);
    }
    #[tokio::test]
    async fn pinned_http_and_tcp() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let tcp = authorize("tcp", "127.0.0.1", port, "", true).unwrap();
        exchange(&tcp, None).await.unwrap();
        listener.accept().await.unwrap();
        for (code, expected) in [
            (200, None),
            (302, Some(Error::Http(302))),
            (503, Some(Error::Http(503))),
        ] {
            let g = authorize("http", "127.0.0.1", port, "fixture.invalid", true).unwrap();
            let server = async {
                let (mut client, _) = listener.accept().await.unwrap();
                let mut buf = [0; 512];
                let n = client.read(&mut buf).await.unwrap();
                assert!(buf[..n].starts_with(b"HEAD / HTTP/1.1\r\nHost: fixture.invalid:"));
                client
                    .write_all(
                        format!("HTTP/1.1 {code} Test\r\nLocation: http://blocked.invalid\r\n\r\n")
                            .as_bytes(),
                    )
                    .await
                    .unwrap();
            };
            let (out, _) = tokio::time::timeout(std::time::Duration::from_secs(3), async {
                tokio::join!(exchange(&g, None), server)
            })
            .await
            .unwrap();
            assert_eq!(out.err(), expected);
        }
    }

    #[tokio::test]
    async fn udp_requires_valid_answer() {
        let server = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let g = authorize(
            "dns",
            "127.0.0.1",
            server.local_addr().unwrap().port(),
            "fixture.invalid",
            true,
        )
        .unwrap();
        for valid in [true, false] {
            let fixture = async {
                let mut b = [0; 512];
                let (n, peer) = server.recv_from(&mut b).await.unwrap();
                b[2] = 0x81;
                b[7] = 1;
                if !valid {
                    b[0] ^= 1
                }
                b[n..n + 16]
                    .copy_from_slice(&[192, 12, 0, 1, 0, 1, 0, 0, 0, 5, 0, 4, 192, 0, 2, 1]);
                server.send_to(&b[..n + 16], peer).await.unwrap();
            };
            let (out, _) = tokio::time::timeout(std::time::Duration::from_secs(3), async {
                tokio::join!(exchange(&g, None), fixture)
            })
            .await
            .unwrap();
            assert_eq!(out.is_ok(), valid);
        }
    }
}

#[cfg(test)]
mod certificate_tests {
    use super::*;
    use openssl::{
        pkey::PKey,
        rsa::Rsa,
        ssl::{Ssl, SslAcceptor},
        x509::{X509, X509NameBuilder, extension::SubjectAlternativeName},
    };
    #[tokio::test]
    async fn tls_identity_and_expiry() {
        let key = PKey::from_rsa(Rsa::generate(2048).unwrap()).unwrap();
        let mut name = X509NameBuilder::new().unwrap();
        name.append_entry_by_text("CN", "fixture.invalid").unwrap();
        let name = name.build();
        let mut cert = X509::builder().unwrap();
        cert.set_version(2).unwrap();
        cert.set_pubkey(&key).unwrap();
        cert.set_subject_name(&name).unwrap();
        cert.set_issuer_name(&name).unwrap();
        cert.set_not_before(&Asn1Time::days_from_now(0).unwrap())
            .unwrap();
        cert.set_not_after(&Asn1Time::days_from_now(1).unwrap())
            .unwrap();
        cert.append_extension(
            SubjectAlternativeName::new()
                .dns("fixture.invalid")
                .build(&cert.x509v3_context(None, None))
                .unwrap(),
        )
        .unwrap();
        cert.sign(&key, openssl::hash::MessageDigest::sha256())
            .unwrap();
        let cert = cert.build();
        let mut accept = SslAcceptor::mozilla_intermediate(SslMethod::tls_server()).unwrap();
        accept.set_certificate(&cert).unwrap();
        accept.set_private_key(&key).unwrap();
        let accept = accept.build();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        for (trust, host, success) in [
            (false, "fixture.invalid", false),
            (true, "wrong.invalid", false),
            (true, "fixture.invalid", true),
        ] {
            let mut c = SslConnector::builder(SslMethod::tls_client()).unwrap();
            if trust {
                c.cert_store_mut().add_cert(cert.clone()).unwrap()
            }
            let c = c.build();
            let g = authorize(
                "https",
                "127.0.0.1",
                listener.local_addr().unwrap().port(),
                host,
                true,
            )
            .unwrap();
            let server = async {
                let (client, _) = listener.accept().await.unwrap();
                let mut stream =
                    tokio_openssl::SslStream::new(Ssl::new(accept.context()).unwrap(), client)
                        .unwrap();
                if Pin::new(&mut stream).accept().await.is_ok() {
                    let mut buf = [0; 512];
                    assert!(stream.read(&mut buf).await.unwrap() > 0);
                    stream.write_all(b"HTTP/1.1 200 OK\r\n\r\n").await.unwrap();
                }
            };
            let (out, _) = tokio::time::timeout(std::time::Duration::from_secs(3), async {
                tokio::join!(exchange(&g, Some(&c)), server)
            })
            .await
            .unwrap();
            if success {
                assert_eq!(out.unwrap().expiry, Some(cert.not_after().to_string()))
            } else {
                assert_eq!(out.err(), Some(Error::Tls))
            }
        }
    }
}

pub use crate::security::{PanelGrant, panel as approve_panel, sui as approve_sui};
pub async fn read_panel(
    grant: &PanelGrant,
    token: &str,
    connector: &SslConnector,
) -> Result<Vec<u8>> {
    if token.is_empty()
        || token.len() > 4096
        || !token
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-._~+/=".contains(&b))
    {
        return Err(Error::Local);
    }
    let authentication = if grant.path() == "/apiv2/status?r=sbd" {
        "Token:"
    } else {
        "Authorization: Bearer"
    };
    let g = &grant.endpoint;
    let socket = TcpStream::connect(g.address())
        .await
        .map_err(|_| Error::Connect)?;
    if socket.peer_addr().ok() != Some(g.address()) {
        return Err(Error::Connect);
    }
    let ssl = connector
        .configure()
        .and_then(|cfg| cfg.into_ssl(g.host()))
        .map_err(|_| Error::Tls)?;
    let mut stream = tokio_openssl::SslStream::new(ssl, socket).map_err(|_| Error::Tls)?;
    Pin::new(&mut stream)
        .connect()
        .await
        .map_err(|_| Error::Tls)?;
    let request = format!(
        "GET {} HTTP/1.1\r\nHost: {}:{}\r\nAccept: application/json\r\n{authentication} {}\r\nConnection: close\r\n\r\n",
        grant.path(),
        g.host(),
        g.address().port(),
        token
    );
    stream
        .write_all(request.as_bytes())
        .await
        .map_err(|_| Error::Protocol)?;
    read_json(stream).await
}

async fn read_json(mut stream: impl AsyncRead + Unpin) -> Result<Vec<u8>> {
    let mut buf = [0; 8192];
    let mut used = 0;
    let split = loop {
        if used == buf.len() {
            return Err(Error::Limit);
        }
        let n = stream
            .read(&mut buf[used..])
            .await
            .map_err(|_| Error::Protocol)?;
        if n == 0 {
            return Err(Error::Protocol);
        }
        used += n;
        if let Some(i) = buf[..used].windows(4).position(|s| s == b"\r\n\r\n") {
            break i + 4;
        }
    };
    let mut lines = std::str::from_utf8(&buf[..split - 4])
        .map_err(|_| Error::Protocol)?
        .split("\r\n");
    if !lines
        .next()
        .is_some_and(|s| s.starts_with("HTTP/1.1 200 ") || s.starts_with("HTTP/1.0 200 "))
    {
        return Err(Error::Protocol);
    }
    let mut length = None;
    let mut json = false;
    for line in lines {
        let (key, value) = line.split_once(':').ok_or(Error::Protocol)?;
        match key.trim().to_ascii_lowercase().as_str() {
            "content-length" if length.is_none() => {
                length = Some(value.trim().parse::<usize>().map_err(|_| Error::Protocol)?)
            }
            "content-type" if !json => {
                if !value
                    .split(';')
                    .next()
                    .is_some_and(|v| v.trim().eq_ignore_ascii_case("application/json"))
                {
                    return Err(Error::Protocol);
                }
                json = true
            }
            "content-length" | "transfer-encoding" | "content-encoding" | "content-type" => {
                return Err(Error::Protocol);
            }
            _ => (),
        }
    }
    let n = length
        .filter(|v| json && *v <= 16384 && *v >= used - split)
        .ok_or(Error::Limit)?;
    let mut body = vec![0; n];
    body[..used - split].copy_from_slice(&buf[split..used]);
    stream
        .read_exact(&mut body[used - split..])
        .await
        .map_err(|_| Error::Protocol)?;
    Ok(body)
}
#[tokio::test]
async fn panel_envelope() {
    for (status, n, ok) in [
        (200, 2, true),
        (301, 2, false),
        (200, 16385, false),
        (200, 3, false),
    ] {
        let response = format!(
            "HTTP/1.1 {status} Test\r\nContent-Type: application/json\r\nContent-Length: {n}\r\n\r\n{{}}"
        );
        assert_eq!(read_json(response.as_bytes()).await.is_ok(), ok);
    }
}

pub fn agent_tls() -> crate::wire::R<SslConnector> {
    use openssl::{
        ssl::SslFiletype,
        x509::{X509, store::X509StoreBuilder},
    };
    let mut store = X509StoreBuilder::new()?;
    store.add_cert(X509::from_pem(&std::fs::read("ca.pem")?)?)?;
    let mut b = SslConnector::builder(SslMethod::tls_client())?;
    b.set_cert_store(store.build());
    b.set_min_proto_version(Some(SslVersion::TLS1_2))?;
    b.set_certificate_file("agent.pem", SslFiletype::PEM)?;
    b.set_private_key_file("agent.key", SslFiletype::PEM)?;
    b.check_private_key()?;
    Ok(b.build())
}
pub async fn upload(
    g: &Grant,
    tls: &SslConnector,
    batch: &crate::wire::Batch,
) -> crate::wire::R<()> {
    use crate::wire::{FRAME, SERVER};
    if g.protocol() != Protocol::Https || g.host() != SERVER {
        return Err("invalid destination".into());
    }
    let body = serde_json::to_vec(batch)?;
    if body.len() > FRAME {
        return Err("batch too large".into());
    }
    let socket = TcpStream::connect(g.address()).await?;
    if socket.peer_addr()? != g.address() {
        return Err("unexpected peer".into());
    }
    let mut stream = tokio_openssl::SslStream::new(tls.configure()?.into_ssl(SERVER)?, socket)?;
    Pin::new(&mut stream).connect().await?;
    stream.write_u32(body.len() as u32).await?;
    stream.write_all(&body).await?;
    if stream.read_u64().await? != batch.seq {
        return Err("no acknowledgement".into());
    }
    Ok(())
}

/// Only fixed local tools. No user-specified program, arguments or proxy environment.
pub enum LocalTool<'a> {
    AgentPing,
    Echo(Grant),
    Route(Grant),
    Path(Grant),
    Throughput(Grant),
    Link(&'a str),
    Traffic(&'a str),
}

pub async fn local_sample(tool: LocalTool<'_>) -> Result<String> {
    use LocalTool::*;
    let stderr = matches!(tool, Echo(_));
    let seconds = match tool {
        Route(_) | Path(_) => 16,
        _ => 4,
    };
    let mut cmd = match tool {
        Echo(ref g) | Route(ref g) | Path(ref g) | Throughput(ref g) => {
            let ip = g.address().ip().to_string();
            let family = if g.address().is_ipv4() { "-4" } else { "-6" };
            let (exe, args): (&str, &[&str]) = match (&tool, g.protocol()) {
                (Echo(_), Protocol::Icmp) => ("/usr/bin/fping", &[family, "-q", "-C", "3", &ip]),
                (Route(_), Protocol::Trace) => (
                    "/usr/bin/traceroute",
                    &[family, "-n", "-I", "-q", "1", "-m", "12", "-w", "1", &ip],
                ),
                (Path(_), Protocol::Trace) => (
                    "/usr/bin/mtr",
                    &[family, "-n", "-j", "-c", "2", "-m", "12", &ip],
                ),
                (Throughput(_), Protocol::Tcp) if g.address().port() == 5201 => (
                    "/usr/bin/iperf3",
                    &[family, "-J", "-t", "1", "-b", "1M", "-c", &ip],
                ),
                _ => return Err(Error::Local),
            };
            let mut c = tokio::process::Command::new(exe);
            c.args(args);
            c
        }
        AgentPing => {
            let g = authorize("tcp", "127.0.0.1", 10050, "", true).map_err(|_| Error::Local)?;
            let mut c = tokio::process::Command::new("/usr/bin/zabbix_get");
            c.args([
                "-s",
                &g.address().ip().to_string(),
                "-p",
                "10050",
                "-k",
                "agent.ping",
                "-t",
                "2",
            ]);
            c
        }
        Link(dev) | Traffic(dev) => {
            if dev.is_empty()
                || dev.len() > 15
                || dev.starts_with('-')
                || !dev
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
            {
                return Err(Error::Local);
            }
            if matches!(tool, Link(_)) {
                let mut c = tokio::process::Command::new("/usr/sbin/ethtool");
                c.arg(dev);
                c
            } else {
                let mut c = tokio::process::Command::new("/usr/bin/vnstat");
                c.args(["--json", "t", "-i", dev]);
                c
            }
        }
    };
    let mut child = cmd
        .env_clear()
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stderr(if stderr {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(if stderr {
            Stdio::null()
        } else {
            Stdio::piped()
        })
        .kill_on_drop(true)
        .spawn()
        .map_err(|_| Error::Unsupported)?;
    let mut bytes = Vec::new();
    let result = tokio::time::timeout(std::time::Duration::from_secs(seconds), async {
        let pipe: Box<dyn AsyncRead + Unpin> = if stderr {
            Box::new(child.stderr.take().ok_or(Error::Local)?)
        } else {
            Box::new(child.stdout.take().ok_or(Error::Local)?)
        };
        pipe.take(65537)
            .read_to_end(&mut bytes)
            .await
            .map_err(|_| Error::Local)?;
        if bytes.len() > 65536 {
            return Err(Error::Limit);
        }
        let status = child.wait().await.map_err(|_| Error::Local)?;
        if !(status.success() || stderr && status.code() == Some(1)) {
            return Err(Error::Local);
        }
        String::from_utf8(bytes).map_err(|_| Error::Protocol)
    })
    .await
    .unwrap_or(Err(Error::Timeout));
    if result.is_err() {
        let _ = tokio::time::timeout(std::time::Duration::from_millis(250), child.kill()).await;
    }
    result
}

/// Dedicated, operator-approved reporting endpoint. No redirects, proxies or DNS.
#[derive(serde::Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Feed {
    pub ip: String,
    pub port: u16,
    pub host: String,
    pub path: String,
    #[serde(default)]
    pub allow_private: bool,
}
impl Feed {
    pub fn validate(&self) -> Result<Grant> {
        if self.path.len() > 512
            || !self.path.starts_with('/')
            || self.path.contains("..")
            || self.path.contains("//")
            || !self
                .path
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"/_-.:?&=,".contains(&c))
        {
            return Err(Error::Local);
        }
        authorize("https", &self.ip, self.port, &self.host, self.allow_private)
            .map_err(|_| Error::Local)
    }
    pub async fn fetch(&self) -> Result<String> {
        let g = self.validate()?;
        tokio::time::timeout(std::time::Duration::from_secs(6), async {
            let stream = TcpStream::connect(g.address())
                .await
                .map_err(|_| Error::Connect)?;
            if stream.peer_addr().ok() != Some(g.address()) {
                return Err(Error::Connect);
            }
            let ssl = tls()?
                .configure()
                .and_then(|cfg| cfg.into_ssl(g.host()))
                .map_err(|_| Error::Tls)?;
            let mut socket = tokio_openssl::SslStream::new(ssl, stream).map_err(|_| Error::Tls)?;
            Pin::new(&mut socket)
                .connect()
                .await
                .map_err(|_| Error::Tls)?;
            let req = format!(
                "GET {} HTTP/1.0\r\nHost: {}:{}\r\nConnection: close\r\n\r\n",
                self.path,
                g.host(),
                self.port
            );
            socket
                .write_all(req.as_bytes())
                .await
                .map_err(|_| Error::Protocol)?;
            report_body(socket).await
        })
        .await
        .unwrap_or(Err(Error::Timeout))
    }
}
async fn report_body(stream: impl AsyncRead + Unpin) -> Result<String> {
    let mut data = Vec::new();
    stream
        .take(532481)
        .read_to_end(&mut data)
        .await
        .map_err(|_| Error::Protocol)?;
    let split = data
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .ok_or(Error::Protocol)?;
    let body = &data[split + 4..];
    if split + 4 > 8192 || body.len() > 524288 {
        return Err(Error::Limit);
    }
    let mut headers = std::str::from_utf8(&data[..split])
        .map_err(|_| Error::Protocol)?
        .split("\r\n");
    if !headers
        .next()
        .is_some_and(|s| s.starts_with("HTTP/1.0 200 ") || s.starts_with("HTTP/1.1 200 "))
    {
        return Err(Error::Protocol);
    }
    let mut length = None;
    for line in headers {
        let (name, value) = line.split_once(':').ok_or(Error::Protocol)?;
        match name.trim().to_ascii_lowercase().as_str() {
            "content-length" if length.is_none() => {
                length = Some(value.trim().parse::<usize>().map_err(|_| Error::Protocol)?)
            }
            "content-length" | "transfer-encoding" | "content-encoding" => {
                return Err(Error::Protocol);
            }
            _ => (),
        }
    }
    if length.is_some_and(|n| n != body.len()) {
        return Err(Error::Protocol);
    }
    String::from_utf8(body.to_vec()).map_err(|_| Error::Protocol)
}
#[tokio::test]
async fn feed_limits() {
    let mut feed = Feed {
        host: "export.example".into(),
        port: 443,
        ip: "169.254.169.254".into(),
        path: "/metrics".into(),
        allow_private: true,
    };
    assert!(feed.validate().is_err());
    feed.ip = "127.0.0.1".into();
    assert!(feed.validate().is_ok());
    feed.path = "/\r\n".into();
    assert!(feed.validate().is_err());
    assert_eq!(
        report_body(&b"HTTP/1.0 200 OK\r\nContent-Length: 1\r\n\r\n0"[..])
            .await
            .unwrap(),
        "0"
    );
    for raw in [
        "HTTP/1.0 302 Found\r\n\r\n",
        "HTTP/1.0 200 OK\r\nContent-Length: 9\r\n\r\nx",
        "HTTP/1.0 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n",
    ] {
        assert!(report_body(raw.as_bytes()).await.is_err());
    }
}

impl Feed {
    /// One pinned JSON POST, shared by private notification destinations.
    pub async fn post(&self, body: &[u8], signature: Option<&str>) -> Result<String> {
        let grant = self.validate()?;
        if body.len() > 16384 {
            return Err(Error::Limit);
        }
        let extra = match signature {
            Some(s) if s.len() == 64 && s.bytes().all(|c| c.is_ascii_hexdigit()) => {
                format!("X-INM-SHA256: {s}\r\n")
            }
            None => String::new(),
            _ => return Err(Error::Local),
        };
        tokio::time::timeout(std::time::Duration::from_secs(8),async{
 let stream=TcpStream::connect(grant.address()).await.map_err(|_|Error::Connect)?;
 if stream.peer_addr().ok()!=Some(grant.address()){return Err(Error::Connect);}
 let ssl=tls()?.configure().and_then(|cfg|cfg.into_ssl(grant.host())).map_err(|_|Error::Tls)?;
 let mut socket=tokio_openssl::SslStream::new(ssl,stream).map_err(|_|Error::Tls)?;
 Pin::new(&mut socket).connect().await.map_err(|_|Error::Tls)?;
 let req=format!("POST {} HTTP/1.0\r\nHost: {}:{}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n{extra}Connection: close\r\n\r\n",self.path,grant.host(),self.port,body.len());
 socket.write_all(req.as_bytes()).await.map_err(|_|Error::Protocol)?;
 socket.write_all(body).await.map_err(|_|Error::Protocol)?;
 report_body(socket).await
 }).await.unwrap_or(Err(Error::Timeout))
    }
}
