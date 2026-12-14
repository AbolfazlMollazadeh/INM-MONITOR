# Incident and delivery policy

Key state by source, scope, rule and protocol. Persist thresholds, consecutive samples, last transition and incident ID. Validate that recovery thresholds leave a hysteresis gap. For a high-is-bad rule, open warning or critical after the configured count above the respective limit. Escalate an open warning once. Recover only after consecutive valid samples below the clear limit. Missing or late samples break streaks and leave incidents unresolved. Track staleness separately.

Correlate related symptoms by location, time and shared dependency while retaining individual evidence. Deduplicate by incident, transition and destination. Cooldowns suppress repeated reminders while allowing escalation and recovery. During scheduled maintenance keep observations and suppress delivery. Reevaluate current state at the end and avoid replaying obsolete alarms.

Commit transitions and pending deliveries together. Workers lease records per destination in order. Record success only on positive channel acknowledgment, including Telegram application success, accepted webhook response or durable web inbox receipt. Distinguish acceptance from human reading. Recover expired leases, honor retry hints and retry transient failures with capped exponential backoff and jitter after connectivity returns. Ambiguous results can duplicate delivery. Use idempotency keys where supported. Surface permanent failures and queue saturation locally with manual retry. Never mark abandoned work delivered.

Professional is the default. Custom uses allowlisted fields and escaped text without code execution. [Toxic](TOXIC_MODE.md) requires private explicit opt-in. Keep technical severity, suspected status, timestamps and evidence independent of rendering.

Stability milestones may be enabled at 1, 6, 12 or 24 hours and 3, 7, 15 or 30 days. Require a valid healthy sample in every expected interval for every required signal. Restart coverage on gaps, maintenance or schedule changes. Persist each awarded milestone per streak. Performance awards additionally require sustained configured performance targets throughout a fully covered window.
