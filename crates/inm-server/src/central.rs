use inm_server::wire::*;
use openssl::{
    asn1::Asn1Time,
    bn::BigNum,
    hash::MessageDigest,
    pkey::{HasPublic, PKey, Private},
    rsa::Rsa,
    ssl::{Ssl, SslAcceptor, SslMethod, SslOptions, SslVerifyMode},
    x509::{
        X509, X509NameBuilder,
        extension::{BasicConstraints, ExtendedKeyUsage, KeyUsage, SubjectAlternativeName},
    },
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, VecDeque},
    fs,
    io::{Read, Write},
    pin::Pin,
    time::{Duration, Instant},
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
};
#[derive(Serialize, Deserialize, Default)]
struct Node {
    location: String,
    grant: Option<(String, u64)>,
    fingerprint: Option<String>,
    last: u64,
    previous: Option<Batch>,
    current: Option<Batch>,
}
type Registry = BTreeMap<String, Node>;
fn read() -> R<Registry> {
    load("nodes.json", 12 * 1024 * 1024)
}
fn commit(reg: &Registry) -> R<()> {
    save("nodes.json", &serde_json::to_vec(reg)?)
}
fn cert<T: HasPublic>(
    name: &str,
    key: &PKey<T>,
    ca: Option<&X509>,
    sign: &PKey<Private>,
) -> R<X509> {
    let mut b = X509::builder()?;
    b.set_version(2)?;
    let serial = BigNum::from_hex_str(&random()?[..36])?.to_asn1_integer()?;
    b.set_serial_number(&serial)?;
    let mut n = X509NameBuilder::new()?;
    n.append_entry_by_text("CN", name)?;
    let n = n.build();
    b.set_subject_name(&n)?;
    b.set_issuer_name(ca.map(|c| c.subject_name()).unwrap_or(&n))?;
    b.set_pubkey(key)?;
    let from = Asn1Time::days_from_now(0)?;
    let until = Asn1Time::days_from_now(if ca.is_none() { 730 } else { 365 })?;
    b.set_not_before(&from)?;
    b.set_not_after(&until)?;
    if ca.is_none() {
        b.append_extension(BasicConstraints::new().critical().ca().build()?)?;
        b.append_extension(KeyUsage::new().key_cert_sign().crl_sign().build()?)?;
    } else {
        b.append_extension(BasicConstraints::new().critical().build()?)?;
        let mut usage = ExtendedKeyUsage::new();
        if name == SERVER {
            usage.server_auth();
            let ext = SubjectAlternativeName::new()
                .dns(SERVER)
                .build(&b.x509v3_context(ca.map(|c| c.as_ref()), None))?;
            b.append_extension(ext)?;
        } else {
            usage.client_auth();
        }
        b.append_extension(usage.build()?)?;
    }
    b.sign(sign, MessageDigest::sha256())?;
    Ok(b.build())
}
fn initialize() -> R<()> {
    if ["ca.key", "ca.pem", "server.key", "server.pem", "nodes.json"]
        .iter()
        .any(|f| std::path::Path::new(f).exists())
    {
        return Err("already initialized".into());
    }
    let key = PKey::from_rsa(Rsa::generate(3072)?)?;
    let ca = cert("INM local CA", &key, None, &key)?;
    let server = PKey::from_rsa(Rsa::generate(2048)?)?;
    let leaf = cert(SERVER, &server, Some(&ca), &key)?;
    save("ca.key", &key.private_key_to_pem_pkcs8()?)?;
    save("ca.pem", &ca.to_pem()?)?;
    save("server.key", &server.private_key_to_pem_pkcs8()?)?;
    save("server.pem", &leaf.to_pem()?)?;
    commit(&Registry::new())
}
fn fingerprint(c: &X509) -> R<String> {
    Ok(hex(&c.digest(MessageDigest::sha256())?))
}
fn hash(token: &str) -> String {
    hex(&openssl::sha::sha256(token.as_bytes()))
}
pub fn manage(args: &[&str]) -> R<()> {
    private()?;
    if args == ["receiver"] {
        let _only = lock("receiver.lock")?;
        return tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?
            .block_on(receiver());
    }
    let _guard = lock("registry.lock")?;
    if args == ["central-init"] {
        return initialize();
    }
    let mut reg = read()?;
    let now = now()?;
    match args {
        ["compare", path] => return compare(&reg, path, now),
        ["invite", id, location] if valid(id) && valid(location) => {
            if !std::path::Path::new("ca.pem").exists() || reg.len() >= 64 && !reg.contains_key(*id)
            {
                return Err("registry unavailable".into());
            }
            let token = random()?;
            let n = reg.entry(id.to_string()).or_default();
            if n.fingerprint.is_some() && n.location != *location {
                return Err("location mismatch".into());
            }
            n.location = location.to_string();
            n.grant = Some((hash(&token), now + 600));
            commit(&reg)?;
            writeln!(std::io::stdout(), "{token}")?;
        }
        ["enroll", id, path] => {
            let n = reg.get_mut(*id).ok_or("unknown node")?;
            let mut input = String::new();
            std::io::stdin().take(66).read_to_string(&mut input)?;
            let (digest, expires) = n.grant.take().ok_or("no invitation")?;
            if now >= expires
                || !openssl::memcmp::eq(digest.as_bytes(), hash(input.trim()).as_bytes())
            {
                return Err("invalid invitation".into());
            }
            let pubkey =
                PKey::public_key_from_pem(crate::config::read_text(path.as_ref())?.as_bytes())?;
            if pubkey.rsa()?.size() < 256 {
                return Err("invalid key".into());
            }
            let key = PKey::private_key_from_pem(&fs::read("ca.key")?)?;
            let ca = X509::from_pem(&fs::read("ca.pem")?)?;
            let signed = cert(id, &pubkey, Some(&ca), &key)?;
            n.fingerprint = Some(fingerprint(&signed)?);
            n.last = 0;
            n.previous = None;
            n.current = None;
            commit(&reg)?;
            std::io::stdout().write_all(&signed.to_pem()?)?;
        }
        ["revoke", id] => {
            reg.remove(*id).ok_or("unknown node")?;
            commit(&reg)?;
        }
        ["nodes"] | ["nodes", _] => {
            for (id, n) in &reg {
                let link = if n.fingerprint.is_none() {
                    "pending"
                } else if n.last == 0 {
                    "unseen"
                } else if now.saturating_sub(n.last) >= 90 {
                    "stale"
                } else {
                    "recent"
                };
                let fresh = n
                    .current
                    .as_ref()
                    .is_some_and(|b| now.saturating_sub(b.at) < 90);
                writeln!(
                    std::io::stdout(),
                    "node={id} location={} link={link} recent_batch={fresh} last_contact={}",
                    n.location,
                    n.last
                )?;
                if args.get(1) == Some(&id.as_str()) {
                    writeln!(std::io::stdout(), "{}", serde_json::to_string(&n.current)?)?;
                }
            }
        }
        _ => return Err("invalid command".into()),
    }
    Ok(())
}
fn ingest(n: &mut Node, b: Batch, now: u64) -> bool {
    if !b.check(now) {
        return false;
    }
    if let Some(last) = &n.current {
        if b.seq < last.seq {
            return false;
        }
        if b.seq == last.seq {
            return b == *last;
        }
    }
    n.last = now;
    n.previous = n.current.replace(b);
    true
}
async fn receive(
    stream: TcpStream,
    accept: &SslAcceptor,
    quota: &mut VecDeque<(Instant, String)>,
) -> R<()> {
    let mut tls = tokio_openssl::SslStream::new(Ssl::new(accept.context())?, stream)?;
    Pin::new(&mut tls).accept().await?;
    let peer = fingerprint(&tls.ssl().peer_certificate().ok_or("no certificate")?)?;
    let len = tls.read_u32().await? as usize;
    if len == 0 || len > FRAME {
        return Err("invalid frame".into());
    }
    let mut body = vec![0; len];
    tls.read_exact(&mut body).await?;
    let b: Batch = serde_json::from_slice(&body)?;
    let seq = b.seq;
    {
        let _guard = lock("registry.lock")?;
        let mut reg = read()?;
        let node = reg.get_mut(&b.node).ok_or("unknown")?;
        quota.retain(|(at, _)| at.elapsed() < Duration::from_secs(60));
        if node.fingerprint.as_ref() != Some(&peer)
            || quota.iter().filter(|(_, name)| name == &b.node).count() >= 30
        {
            return Err("denied".into());
        }
        quota.push_back((Instant::now(), b.node.clone()));
        if !ingest(node, b, now()?) {
            return Err("rejected".into());
        }
        commit(&reg)?;
    }
    tls.write_u64(seq).await?;
    Ok(())
}
async fn receiver() -> R<()> {
    let stop = signals()?;
    let mut b = SslAcceptor::mozilla_intermediate(SslMethod::tls_server())?;
    b.set_options(SslOptions::NO_TICKET);
    b.set_verify(SslVerifyMode::PEER | SslVerifyMode::FAIL_IF_NO_PEER_CERT);
    b.set_ca_file("ca.pem")?;
    b.set_certificate_file("server.pem", openssl::ssl::SslFiletype::PEM)?;
    b.set_private_key_file("server.key", openssl::ssl::SslFiletype::PEM)?;
    b.check_private_key()?;
    let accept = b.build();
    let bind = match fs::read_to_string("listen") {
        Ok(v) => v,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => "127.0.0.1:9443".into(),
        Err(e) => return Err(e.into()),
    };
    let listener = TcpListener::bind(bind.trim().parse::<std::net::SocketAddr>()?).await?;
    let mut recent = VecDeque::new();
    let mut quota = VecDeque::new();
    tokio::select! {
        _=stopping(&stop)=>Ok(()),
        result=async{
            loop{
                let (s,addr)=listener.accept().await?;
                let now=Instant::now();
                recent.retain(|(t,_):&(Instant,std::net::IpAddr)|now.duration_since(*t)<Duration::from_secs(60));
                if recent.len()>=240||recent.iter().filter(|(_,ip)|*ip==addr.ip()).count()>=30{tokio::time::sleep(Duration::from_millis(25)).await;continue}
                recent.push_back((now,addr.ip()));
                let _=tokio::time::timeout(Duration::from_secs(3),receive(s,&accept,&mut quota)).await;
            }
        }=>result
    }
}

// Operator maps target names to a comparable service and documents controls.
// No measurement is inferred from silence or from the central link state.
fn compare(reg: &Registry, path: &str, now: u64) -> R<()> {
    assess(
        reg,
        &crate::config::read_text(path.as_ref())?,
        now,
        &mut std::io::stdout(),
    )
}
fn assess(reg: &Registry, text: &str, now: u64, out: &mut impl Write) -> R<()> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Input {
        #[serde(default)]
        series: Vec<Series>,
        #[serde(default)]
        evidence: Vec<toml::Table>,
    }
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Series {
        node: String,
        name: String,
        operator: String,
        path: String,
        target: String,
        controlled: bool,
        inbound: bool,
    }
    let input: Input = toml::from_str(text)?;
    let mut pairs = input.evidence;
    let mut inbound = BTreeMap::<(String, String), Vec<(String, String, u64, String)>>::new();
    for series in input.series {
        if !valid(&series.node)
            || !valid(&series.name)
            || !valid(&series.operator)
            || !valid(&series.path)
            || series.target.is_empty()
            || series.target.len() > 48
            || !series
                .target
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
        {
            return Err("invalid series".into());
        }
        let n = reg.get(&series.node).ok_or("unknown node")?;
        let mut missing = || {
            writeln!(
                out,
                "node={} target={} confidence=insufficient reason=missing_or_stale",
                series.node, series.target
            )
        };
        let (Some(a), Some(b)) = (&n.previous, &n.current) else {
            missing()?;
            continue;
        };
        if a.epoch != b.epoch
            || a.seq.checked_add(1) != Some(b.seq)
            || now.saturating_sub(n.last) >= 90
        {
            missing()?;
            continue;
        }
        let Some(latest) = b.observations.iter().find(|r| {
            r.scope == "outbound" && r.metric.ends_with(&format!(".{}.elapsed_us", series.name))
        }) else {
            missing()?;
            continue;
        };
        let Some(first) = a.observations.iter().find(|r| r.metric == latest.metric) else {
            missing()?;
            continue;
        };
        if latest.at > now
            || now.saturating_sub(first.at) > 60
            || !(25..=35).contains(&latest.at.saturating_sub(first.at))
        {
            missing()?;
            continue;
        }
        let parts: Vec<_> = latest.metric.split('.').collect();
        if parts.len() != 5 {
            missing()?;
            continue;
        }
        let protocol = parts[2];
        if protocol == "trace" {
            missing()?;
            continue;
        }
        let status = |r: &Reading| match r.status.as_str() {
            "measured" => "ok",
            "tls" if protocol == "https" => "tls",
            "failed" | "timeout" if protocol != "dns" => "failed",
            "failed" => "failed",
            _ => "missing",
        };
        let prev = status(first);
        let current = status(latest);
        if series.inbound {
            if !matches!(protocol, "tcp" | "http" | "https")
                || !series.controlled
                || series.path == "unknown"
                || n.location == "unknown"
            {
                missing()?;
                continue;
            }
            let symptom = match (prev, current) {
                ("failed", "failed") => "failed",
                ("failed", "ok") => "recovery_observed",
                (_, "ok") => "reachable",
                _ => "insufficient",
            };
            inbound
                .entry((series.target, protocol.into()))
                .or_default()
                .push((series.node, series.path, latest.at, symptom.into()));
            continue;
        }
        let mut row = toml::Table::new();
        for (k, v) in [
            ("target", series.target.as_str()),
            ("observer", &series.node),
            ("operator", &series.operator),
            ("path", &series.path),
            ("group", parts[1]),
            ("protocol", protocol),
            ("previous", prev),
            ("current", current),
        ] {
            row.insert(k.into(), v.into());
        }
        row.insert("baseline".into(), false.into());
        row.insert("controlled".into(), series.controlled.into());
        row.insert("interval".into(), 30.into());
        row.insert("at".into(), (latest.at as i64).into());
        pairs.push(row);
        writeln!(
            out,
            "observer={} location={} previous_at={}",
            series.node, n.location, first.at
        )?;
    }
    for ((target, protocol), rows) in inbound {
        let conflict = rows
            .iter()
            .any(|r| matches!(r.3.as_str(), "reachable" | "recovery_observed"));
        let independent = rows.iter().any(|a| {
            rows.iter().any(|b| {
                a.0 != b.0
                    && a.1 != b.1
                    && a.3 == "failed"
                    && b.3 == "failed"
                    && a.2.abs_diff(b.2) <= 30
            })
        });
        let result = if independent && !conflict {
            "service_failure confidence=moderate"
        } else {
            "insufficient confidence=insufficient"
        };
        writeln!(
            out,
            "direction=inbound target={target} protocol={protocol} assessment={result} conflicting_success={conflict} observations={rows:?} alternatives=listener,nat,firewall,transit"
        )?;
    }
    let mut table = toml::Table::new();
    table.insert(
        "evidence".into(),
        toml::Value::Array(pairs.into_iter().map(toml::Value::Table).collect()),
    );
    crate::diagnosis::evaluate_table(&table, now, out)?;
    Ok(())
}

pub fn metrics(now: u64) -> R<std::collections::BTreeMap<String, Option<f64>>> {
    let mut values = BTreeMap::new();
    for (id, n) in read()? {
        if n.fingerprint.is_none() {
            continue;
        }
        values.insert(
            format!("agent.{id}.age"),
            now.checked_sub(n.last)
                .filter(|_| n.last != 0)
                .map(|v| v as f64),
        );
        if let Some(b) = n.current {
            for s in b.observations {
                if values.len() >= 4096 {
                    break;
                }
                values.insert(
                    format!("agent.{id}.{}", s.metric),
                    s.value
                        .filter(|_| now.checked_sub(s.at).is_some_and(|age| age <= 120))
                        .map(|n| n as f64),
                );
            }
        }
    }
    Ok(values)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn paired_outbound_and_inbound() {
        let mut reg = Registry::new();
        for id in ["iran", "outside"] {
            let mut node = Node {
                location: id.into(),
                ..Default::default()
            };
            for seq in 1..=2 {
                let at = 100 + seq * 30;
                let b = Batch {
                    node: id.into(),
                    epoch: "a".repeat(64),
                    at,
                    seq,
                    dropped: 0,
                    source: "local-linux".into(),
                    provenance: "agent".into(),
                    observations: vec![Reading {
                        metric: "net.domestic.tcp.web.elapsed_us".into(),
                        unit: "microseconds".into(),
                        at,
                        scope: "outbound".into(),
                        value: None,
                        status: "failed".into(),
                    }],
                };
                assert!(ingest(&mut node, b.clone(), at));
                assert!(ingest(&mut node, b, at + 1));
                assert_eq!(node.last, at);
            }
            reg.insert(id.into(), node);
        }
        let text=["iran","outside"].iter().flat_map(|id|[false,true].map(|inbound|format!("[[series]]\nnode='{id}'\nname='web'\noperator='op'\npath='{id}'\ntarget='web'\ncontrolled=true\ninbound={inbound}\n"))).collect::<String>();
        let mut out = vec![];
        assess(&reg, &text, 160, &mut out).unwrap();
        let result = String::from_utf8(out).unwrap();
        assert!(
            result.contains("direction=inbound")
                && result.contains("service_failure confidence=moderate")
                && result.contains("tcp_anomaly")
        );
        let mut out = vec![];
        assess(&reg, &text, 260, &mut out).unwrap();
        let result = String::from_utf8(out).unwrap();
        assert!(result.contains("missing_or_stale") && !result.contains("service_failure"));
    }
}
