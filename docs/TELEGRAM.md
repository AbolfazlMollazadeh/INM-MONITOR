# Private Telegram integration · [فارسی](TELEGRAM.fa.md)

Use a dedicated bot and one authorized private administrator. Follow the [Bot API](https://core.telegram.org/bots/api) instructions to start the bot privately and obtain your own numeric chat ID. In the 0700 application directory configure telegram.toml. Replace the documentation address with an independently authorized current public address for api.telegram.org. TLS identity verification remains mandatory. Update the pin if Telegram changes addresses.

```toml
ip = "192.0.2.1"
chat = 123
admin = 123
mode = "professional"
nodes = ["iran1"]
daily = true
milestones = [1,6,12,24,72,168,360,720]
```

```bash
umask 077
read -rsp 'Bot token: ' token
printf '%s' "$token" > bot.token
unset token
chmod 600 bot.token
inm-monitor telegram check
inm-monitor telegram test
inm-monitor telegram status
```

Run `inm-monitor telegram send` after every [alerts check](INCIDENTS.md). Run `inm-monitor telegram poll` separately to accept private /start, /help, /status, /nodes, /network, /resources, /incidents, /capacity and /health commands. Responses provide summary counts only. No shell or configuration commands. Allow at least two seconds between operations. Test messages use the same queue. Only a Bot API receipt increments accepted. The last 512 local incident events feed a private 128-message queue with exponential backoff and expiration after seven days or 32 attempts. Any telegram.toml edit invalidates previously queued text. Check dropped counters. Internet loss prevents immediate delivery. A crash during acceptance can duplicate delivery. Protect state and tokens on encrypted storage.

Professional is the default. Use mode="custom" with template="Status {state}" for validated literal text. Including {value} explicitly shares numeric evidence. The opt-in mode="toxic" uses Persian variants, retaining selection across retries. The experimental renderer uses a generic Persian failure pair when unsupported by a specific eligible event. Recovery uses generic praise. Coverage refers to configured rules, not whole-host uptime. Evaluate every 30 seconds. Gaps over 60 seconds reset coverage. Daily summaries report the current rule counts once per UTC day. No public rendering or live verification.
