# Incident and delivery policy

Key state by source, scope, rule and protocol. Persist thresholds, consecutive samples, last transition and incident ID. Validate that recovery thresholds leave a hysteresis gap. For a high-is-bad rule, open warning or critical after the configured count above the respective limit. Escalate an open warning once. Recover only after consecutive valid samples below the clear limit. Missing or late samples break streaks and leave incidents unresolved. Track staleness separately.

Correlate related symptoms by location, time and shared dependency while retaining individual evidence. Deduplicate by incident, transition and destination. Cooldowns suppress repeated reminders while allowing escalation and recovery. During scheduled maintenance keep observations and suppress delivery. Reevaluate current state at the end and avoid replaying obsolete alarms.

Commit transitions and pending deliveries together. Workers lease records in order per incident and destination. Record success only on positive channel acknowledgment, including Telegram application success, accepted webhook response or durable web inbox receipt. Distinguish acceptance from human reading. Recover expired leases, honor retry hints and retry transient failures with capped exponential backoff and jitter after connectivity returns. Ambiguous results can duplicate delivery. Use idempotency keys where supported. Surface permanent failures and queue saturation locally with manual retry. Never mark abandoned work delivered.

Professional is the default. Custom uses allowlisted fields and escaped text without code execution. [Toxic](TOXIC_MODE.md) requires private explicit opt-in. Keep technical severity, suspected status, timestamps and evidence independent of rendering.

Stability milestones may be enabled at 1, 6, 12 or 24 hours and 3, 7, 15 or 30 days. Require a valid healthy sample in every expected interval for every required signal. Restart coverage on gaps, maintenance or schedule changes. Persist each awarded milestone per streak. Performance awards additionally require sustained configured performance targets throughout a fully covered window.

## Bounded outbox and failure handling

Proposed configurable per-installation limits are 10,000 pending entries or 32 MiB of serialized records including metadata, whichever fills first. Reserve the last 20% of both limits for critical transitions and their recoveries. Bound dead letters within the same limits. Track physical DB, WAL and spool consumption separately. Require positive finite caps and reject settings that consume reserved disk headroom.

Priority from highest to lowest is critical open/escalation and paired recovery, other transitions, reminders, achievements. Preserve causal order per incident and destination across priorities. Coalesce reminders by incident and destination, suppress outdated reminders after closure and expire achievements after one hour. Measure age from the original enqueue time. Retain reminders up to six hours and transitions up to seven days. Expiration is an explicit undelivered outcome with reason and incident reference. Keep bounded aggregate loss totals by reason, priority and destination class after payload removal. Prune terminal detail after 30 days or earlier under a separate 8 MiB history cap. Keep incident history under its own retention policy.

Retry transient or ambiguous outcomes with full jitter from zero to min(5 seconds × 2^retry, 30 minutes), honoring longer destination retry hints within expiry. Stop automatic attempts after 384 attempts or age expiry, whichever comes first. Hold exhausted and permanent failures for authorized manual review until expiry. Never reset original age on retry. Only positive acknowledgment commits delivery. A crash after acceptance but before commit may duplicate a send.

| Condition | Admission, durability and recovery |
|---|---|
| Telegram, webhook or internet unavailable | Isolate destination backoff. Continue local inbox and collection. Persist pending work within limits. Do not retry permanent destination errors automatically |
| Queue full or disk at 80% used | Warn through local health, coalesce reminders, reject new achievements and reclaim expired or lower-priority non-transition entries with accounting. Preserve reserved capacity |
| Disk at 90% used | Pause optional writes and exports, prune eligible history, admit only transitions and health accounting. Never evict unacknowledged transitions silently |
| No queue room for transition but DB writable | Commit incident change with compact undelivered marker and loss count in the same transaction. Mark delivery degraded. Require review before any reconstruction from incident history |
| DB unavailable, disk full or transaction failure | Roll back failed transaction. Declare durability degraded immediately. Pause delivery without a durable lease. Keep at most 128 volatile transitions or 256 KiB for five minutes. Preserve critical work first. Report rejected, expired and displaced items through counters and rate-limited local health logs |
| Storage and delivery both fail | Apply the same volatile bounds. Continue bounded observation where possible, expose stale or incomplete state and stop claiming persistence. No unlimited retention guarantee |
| Crash or restart | Recover committed state, deduplicate by transition ID and reclaim expired leases. Treat unclean intervals as possible loss even if no counts survive. Report unknown loss extent when storage and logs were unavailable |
| Recovery | Verify writes and local health, reconcile surviving volatile transitions in sequence, persist gap summaries, then revalidate destinations and expire stale work. Drain at up to two sends per second per destination and eight globally with fair scheduling. Resume normal admission below 75% disk and queue usage |

Expose depth, bytes, oldest age, durable versus volatile state, last acknowledgment and loss counts locally without external delivery. Carry forward degraded status until reconciliation. Do not fabricate exact loss counts after crashes.

## Notification field policy

Build typed projections from scratch. Base fields are event category, severity, state including suspected status, UTC time and an opaque destination-specific incident reference. A private diagnostic notice also carries direction, protocol, qualitative confidence and a sanitized reason code with a local evidence reference. Keep these technical fields separate from localized prose. Apply [template eligibility](TOXIC_MODE.md) only after field authorization.

| Destination | Default allowlist | Optional disclosure |
|---|---|---|
| Telegram | Base and minimal diagnostic fields, professional text | Approved private chat may enable display name, geographic label and sanitized evidence summary |
| Webhook | Base and minimal diagnostic fields in a fixed versioned schema | Approved private endpoint may separately enable display name, IP, hostname, geographic label, opaque panel alias, aggregate user counts, coarse topology and sanitized diagnostic evidence |
| Local dashboard | Base and diagnostic fields for authenticated viewers | Role and scope grants control each of the eight optional webhook fields separately |
| Public status | Explicitly published service alias, approved state and update time only | Approved public maintenance summary only. No internal labels, links to private evidence or Toxic Mode |
| Future integration | Empty, disabled | Require reviewed independent allowlist before enablement |
| Sponsor | Empty | No operational data |

Deny all unlisted fields. Default every optional field off per destination. Custom text cannot extend permissions. Never include panel credentials, API tokens, private keys, subscription URLs, VPN user UUIDs, individual configurations, raw panel responses or unredacted authorization headers in payloads, logs or previews. Transport authentication remains separate. Recheck permissions before retries and suppress revoked messages with an audited outcome.
