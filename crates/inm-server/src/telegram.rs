//! Single authorized private chat per installation. No incoming command can mutate state.
use super::*;
use serde_json::{Value, json};
const FILE: &str = "bot-state.json";
const CATALOG: &str = include_str!("../../../docs/TOXIC_MODE.md");
const HOURS: [u64; 8] = [1, 6, 12, 24, 72, 168, 360, 720];
#[derive(Deserialize, Default, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Mode {
    #[default]
    Professional,
    Toxic,
    Custom,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Bot {
    ip: String,
    chat: i64,
    admin: i64,
    #[serde(default)]
    mode: Mode,
    template: Option<String>,
    #[serde(default)]
    nodes: Vec<String>,
    #[serde(default)]
    daily: bool,
    #[serde(default)]
    milestones: Vec<u64>,
}
#[derive(Serialize, Deserialize)]
struct Message {
    at: u64,
    text: String,
    tries: u32,
    next: u64,
}
#[derive(Default, Serialize, Deserialize)]
struct Queue {
    chat: i64,
    policy: String,
    offset: u64,
    seq: u64,
    last: BTreeMap<usize, usize>,
    messages: VecDeque<Message>,
    delivered: u64,
    dropped: u64,
    day: u64,
    previous: u64,
    since: u64,
    awarded: u64,
    next: u64,
}
fn commit_bot(q: &Queue) -> R<()> {
    save(FILE, &serde_json::to_vec(q)?)
}
fn row(index: usize) -> R<[String; 2]> {
    if index == 9 {
        return Ok([
            "کصکش یه مشکل پیش اومده، وضعیت رو چک کن.".into(),
            "کصکش هشدار داری، یه نگاهی بنداز.".into(),
        ]);
    }
    let line = CATALOG
        .lines()
        .filter(|l| l.starts_with("| "))
        .skip(1)
        .nth(index)
        .ok_or("catalog")?;
    let mut parts = line.split('|').skip(2).map(str::trim);
    Ok([
        parts.next().ok_or("catalog")?.to_owned(),
        parts.next().ok_or("catalog")?.to_owned(),
    ])
}
impl Queue {
    fn push(&mut self, at: u64, text: String) {
        if self.messages.len() >= 128 {
            self.dropped = self.dropped.saturating_add(1);
            return;
        }
        self.messages.push_back(Message {
            at,
            text,
            tries: 0,
            next: 0,
        });
    }
    fn render(&mut self, b: &Bot, index: usize, state: &str, value: &str) -> R<String> {
        Ok(match b.mode {
            Mode::Professional => format!("INM-MONITOR · {state}"),
            Mode::Custom => b
                .template
                .as_ref()
                .ok_or("template")?
                .replace("{state}", state)
                .replace("{value}", value),
            Mode::Toxic => {
                let mut seed = [0];
                openssl::rand::rand_bytes(&mut seed)?;
                let variant = self
                    .last
                    .get(&index)
                    .map_or(usize::from(seed[0] % 2), |v| usize::from(*v == 0));
                self.last.insert(index, variant);
                row(index)?[variant].clone()
            }
        })
    }
    fn stage(&mut self, b: &Bot, s: &State, time: u64) -> R<()> {
        if let Some(first) = s.history.front() {
            self.dropped = self
                .dropped
                .saturating_add(first.seq.saturating_sub(self.seq.saturating_add(1)));
        }
        for e in &s.history {
            if e.seq <= self.seq {
                continue;
            }
            self.seq = e.seq;
            if !e.notify || !b.subscribed(&e.metric) {
                continue;
            }
            let (idx, kind) = if e.state == "recovered" {
                (4, "recovery")
            } else if e.high && e.metric == "cpu.busy_bp" && e.value.is_some_and(|v| v > 0.) {
                (3, "CPU")
            } else if e.high && e.metric.ends_with(".loss_bp") && e.value.is_some_and(|v| v > 0.) {
                (1, "packet loss")
            } else if e.high
                && e.metric == "diagnosis.suspected_address_restriction"
                && e.value == Some(1.)
            {
                (
                    0,
                    "suspected address restriction (outbound only, check transit and service)",
                )
            } else {
                (9, "monitoring rule")
            };
            let val = e
                .value
                .map_or_else(|| "unavailable".into(), |v| v.to_string());
            let title = self.render(b, idx, &e.state, &val)?;
            self.push(
                e.at,
                format!(
                    "{title}\n#{}, {kind}, {}, UTC {}\n{}",
                    e.seq, e.state, e.at, e.recommendation
                ),
            );
        }
        if b.daily && time / 86400 > self.day {
            self.day = time / 86400;
            self.push(time, summary(s, time));
        }
        if s.at > self.previous {
            if time.saturating_sub(s.at) > 60
                || s.maintenance
                || s.tracks.is_empty()
                || !s.tracks.values().all(|t| {
                    t.level == 0
                        && t.candidate == 0
                        && t.count > 0
                        && t.last == s.at
                        && t.silence <= time
                })
            {
                self.since = 0;
                self.awarded = 0;
            } else if self.since == 0 || s.at - self.previous > 60 {
                self.since = s.at;
                self.awarded = 0;
            }
            self.previous = s.at;
            if self.since > 0 {
                for h in HOURS {
                    if b.milestones.contains(&h)
                        && h > self.awarded
                        && s.at - self.since >= h * 3600
                    {
                        let msg =
                            self.render(b, if h == 168 { 7 } else { 8 }, "stable", &h.to_string())?;
                        self.push(
                            time,
                            format!("{msg}\nConfigured rules clear for {h}h · UTC {time}"),
                        );
                        self.awarded = h;
                    }
                }
            }
        }
        Ok(())
    }
}
fn summary(s: &State, time: u64) -> String {
    format!(
        "INM-MONITOR · UTC {} · {} · {} active rules",
        s.at,
        if s.at > 0 && time.checked_sub(s.at).is_some_and(|n| n <= 60) {
            "recent"
        } else {
            "stale or missing"
        },
        s.tracks.values().filter(|t| t.level > 0).count()
    )
}
impl Bot {
    fn subscribed(&self, key: &str) -> bool {
        !key.starts_with("agent.")
            || key
                .split('.')
                .nth(1)
                .is_some_and(|id| self.nodes.iter().any(|n| n == id))
    }
    fn reply(&self, msg: &Value, s: &State, time: u64) -> Option<String> {
        if msg["chat"]["type"] != "private"
            || msg["chat"]["id"].as_i64() != Some(self.chat)
            || msg["from"]["id"].as_i64() != Some(self.admin)
            || time.checked_sub(msg["date"].as_u64()?)? > 120
        {
            return None;
        }
        let text = msg["text"].as_str()?;
        let prefix = match text {
            "/start" | "/help" => {
                return Some(
                    "/status /nodes /network /resources /incidents /capacity /health".into(),
                );
            }
            "/status" | "/health" | "/incidents" => return Some(summary(s, time)),
            "/nodes" => "agent.",
            "/network" => "network.",
            "/resources" => "memory.",
            "/capacity" => "capacity.",
            _ => return None,
        };
        let rows: Vec<_> = s
            .values
            .iter()
            .filter(|(k, _)| k.starts_with(prefix) && self.subscribed(k))
            .collect();
        Some(format!(
            "{}\n{} available of {} selected measurements",
            summary(s, time),
            rows.iter().filter(|(_, v)| v.is_some()).count(),
            rows.len()
        ))
    }
    fn call(&self, method: &str, data: Value) -> R<Value> {
        let token = secret("bot.token")?;
        if !token.contains(':')
            || token.len() > 160
            || !token
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b":_-".contains(&c))
        {
            return Err("invalid token".into());
        }
        let f = Feed {
            ip: self.ip.clone(),
            host: "api.telegram.org".into(),
            port: 443,
            path: format!("/bot{token}/{method}"),
            allow_private: false,
        };
        let response = runtime()?
            .block_on(f.post(&serde_json::to_vec(&data)?, None))
            .map_err(|_| "bot transport")?;
        let json: Value = serde_json::from_str(&response)?;
        if json["ok"] != true {
            return Err("no acknowledgement".into());
        }
        Ok(json["result"].clone())
    }
}
pub fn command(op: &str) -> R<()> {
    private()?;
    let _guard = lock("bot.lock")?;
    let text = config::read_text("telegram.toml".as_ref())?;
    let b: Bot = toml::from_str(&text)?;
    if b.chat <= 0
        || b.admin != b.chat
        || b.nodes.len() > 128
        || b.nodes.iter().any(|n| !valid(n))
        || b.milestones.iter().any(|n| !HOURS.contains(n))
        || b.mode == Mode::Custom
            && !b.template.as_ref().is_some_and(|s| {
                !s.is_empty()
                    && s.len() <= 256
                    && !s.chars().any(char::is_control)
                    && !s
                        .replace("{state}", "")
                        .replace("{value}", "")
                        .contains(['{', '}'])
            })
    {
        return Err("policy".into());
    }
    let mut q: Queue = load(FILE, 1048576)?;
    let hash = hex(&openssl::sha::sha256(text.as_bytes()));
    if hash != q.policy {
        q.dropped = q.dropped.saturating_add(q.messages.len() as u64);
        q.messages.clear();
        q.chat = b.chat;
        q.policy = hash;
        q.since = 0;
        q.awarded = 0;
    }
    let t = now()?;
    let s = read()?;
    match op {
        "status" => (),
        "check" => {
            if b.call("getMe", json!({}))?["is_bot"] != true {
                return Err("unexpected identity".into());
            }
        }
        "poll" => {
            if t < q.next {
                return Err("rate limit".into());
            }
            q.next = t + 2;
            commit_bot(&q)?;
            let updates = b.call(
                "getUpdates",
                json!({"offset":q.offset,"limit":5,"timeout":0,"allowed_updates":["message"]}),
            )?;
            for update in updates.as_array().ok_or("response")?.iter().take(5) {
                let id = update["update_id"].as_u64().ok_or("update")?;
                if id < q.offset {
                    continue;
                }
                q.offset = id.saturating_add(1);
                if let Some(reply) = b.reply(&update["message"], &s, t) {
                    q.push(t, reply);
                }
            }
            commit_bot(&q)?;
        }
        "send" | "test" => {
            if op == "test" {
                q.push(t, "INM-MONITOR test".into());
            } else {
                q.stage(&b, &s, t)?;
            }
            while q
                .messages
                .front()
                .is_some_and(|m| t.saturating_sub(m.at) > 604800 || m.tries >= 32)
            {
                q.messages.pop_front();
                q.dropped = q.dropped.saturating_add(1);
            }
            commit_bot(&q)?;
            if let Some(m) = q
                .messages
                .front_mut()
                .filter(|m| m.next <= t && q.next <= t)
            {
                let body = json!({"chat_id":b.chat,"text":m.text,"protect_content":true});
                m.next = t + (5u64 << m.tries.min(9)).min(1800);
                m.tries += 1;
                q.next = t + 2;
                commit_bot(&q)?;
                let receipt = b.call("sendMessage", body)?;
                if receipt["message_id"].as_i64().is_none()
                    || receipt["chat"]["id"].as_i64() != Some(b.chat)
                {
                    return Err("receipt".into());
                }
                q.messages.pop_front();
                q.delivered = q.delivered.saturating_add(1);
                commit_bot(&q)?;
            }
        }
        _ => return Err("invalid operation".into()),
    }
    writeln!(
        std::io::stdout(),
        "queued={} accepted={} dropped={}",
        q.messages.len(),
        q.delivered,
        q.dropped
    )?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    fn bot() -> Bot {
        toml::from_str("ip='192.0.2.1'\nchat=123\nadmin=123\nmode='toxic'\nmilestones=[1]").unwrap()
    }
    #[test]
    fn prefixes_and_rotation() {
        let mut q = Queue::default();
        for i in 0..10 {
            let a = q.render(&bot(), i, "", "").unwrap();
            let b = q.render(&bot(), i, "", "").unwrap();
            assert_ne!(a, b);
            for s in [a, b] {
                if i < 4 || i == 9 {
                    assert!(s.starts_with("کصکش"))
                } else {
                    assert!(s.starts_with("کیر دهنت") || s.starts_with("دهن گاییده"))
                }
            }
        }
    }
    #[test]
    fn private_allowlist() {
        let mut m = json!({"chat":{"type":"private","id":123},"from":{"id":123},"date":30,"text":"/status"});
        assert!(bot().reply(&m, &State::default(), 32).is_some());
        assert!(bot().reply(&m, &State::default(), 200).is_none());
        m["from"]["id"] = json!(124);
        assert!(bot().reply(&m, &State::default(), 32).is_none());
    }
    #[test]
    fn breaks_coverage() {
        let mut s = State::default();
        let mut q = Queue::default();
        let b = bot();
        for i in 1..=122 {
            s.at = i * 30;
            s.tracks.insert(
                "cpu".into(),
                Track {
                    last: s.at,
                    count: u32::from(i != 60),
                    ..Default::default()
                },
            );
            q.stage(&b, &s, s.at).unwrap();
        }
        assert!(q.messages.is_empty());
        for i in 123..=181 {
            s.at = i * 30;
            s.tracks.get_mut("cpu").unwrap().last = s.at;
            q.stage(&b, &s, s.at).unwrap();
        }
        assert_eq!(q.messages.len(), 1);
    }
}
