# Verification strategy

Run the four [workspace checks](../README.md) on pushes and pull requests. The [core engine suite](CORE_ENGINE.md) checks the standalone default, observations, identity, configuration, scheduling, CLI and termination. Future suites must distinguish deterministic fixtures from measured production data.

| Boundary | Required regression cases |
|---|---|
| Collectors and scheduler | Missing permissions, counter resets, timeout, cancellation, overload, graceful drain |
| Diagnosis and capacity | Single failure, conflicting vantage points, missing baseline, high user count with healthy resources |
| Storage and agents | SQLite and PostgreSQL migration parity, disk full, replay, revoked identity, restart during acknowledgment |
| Adapters | Sanitized contracts plus authorized upstream integration tests per version, absent vs zero, no mutation or sensitive fields |
| Alerts | Virtual clock, hysteresis, cooldown, gaps, outage retries, template rotation and public exclusion |
| Web and security | Authorization, CSRF, escaping, outbound allowlist enforcement, redaction, RTL and keyboard navigation |
| Packaging | Clean install, repeat install, offline verification, failed upgrade, restore and keep-data checks on every target |

Use isolated local fixtures by default. Require explicit opt-in for real external services. Report unavailable suites and ignored tests with reasons. Block compatibility claims when evidence is missing.

## Required future fixtures and failure exercises

These are acceptance scenarios for later phases. The engine tests cover internal lifecycle only.

- Check module imports against ADR 0002 and reject cycles. Exercise each outbound purpose with denied policy, cancelled work and revoked grants on reused connections.
- Parse synthetic reordered sockstat, sockstat6, snmp and snmp6 fields and saved diagnostic records. Deliberately vary in-use, established, LISTEN and TIME_WAIT totals. Verify missing columns, malformed rows, interrupted dumps, denied permissions and absent families yield unavailable. Assert no duplicate dual-stack, shared container namespace or VPN totals. Reset UDP rate baselines on decrease, namespace replacement and reboot. Never infer UDP sessions.
- For A–C compare one Iranian host with failing local controls, mixed domestic targets and one failed international target. Require scope reduction, then add independent operators to test promotion. For D–F distinguish ICMP failure from successful service exchange, local-only inbound unknown, independent external observers of one service and disconnected agents. For G–J exercise UDP silence, changed TLS configuration, incomplete baseline, shared transit across ASes, contradictory regional observations, clock skew and late replay. Require unknown on missing evidence and explicit alternatives on diagnoses.
- Interrupt rotation before activation, mid-batch and during retirement. Restore historical snapshots with matching, absent and revoked versions. Reject changed record binding and never enable outbound credentials before review.
- Use virtual time to isolate Telegram and webhook outages, saturate both queue caps independently, exercise 80% and 90% disk pressure, total disk failure, concurrent storage and delivery loss and restart before or after acknowledgment. Check transition reserve, reminder coalescing, expiry, retry limits, lease recovery, loss markers, unknown crash gaps, fair drain and absence of false success.
- For every notification channel compare exact allowed keys with permissions off, selectively on and revoked during retry. Reject sensitive fixtures even through custom text. Verify professional default, private opt-in, non-repeating selection across restart and identical authorized retry. Exercise nonzero recovery versus covered zero, missing weekly sample, unsupported restriction evidence and user growth without pressure.
- For every API budget test below, at and above each client and global limit. Include simultaneous expensive work, compressed size expansion, pagination, excessive points, deadline cancellation, slow streams and identity churn. Assert bounded memory, explicit refusal and no ingestion acknowledgment on rejection.
- Repeat the [performance protocol](PERFORMANCE_BUDGET.md) with sub-second allocation spikes, largest historical requests, frequent authorized probes, saturated queues, disconnected spools and database pressure. Compare sampled means and peaks, lifetime high-water marks and isolated cgroup charges. During the 24-hour soak track growth after warm-up and post-drain retention separately.

## Pending platform matrix

| OS | AMD64 | ARM64 |
|---|---|---|
| Ubuntu 22.04 | Pending | Pending |
| Ubuntu 24.04 | Pending | Pending |
| Debian 12 | Pending | Pending |
| Debian 13 | Pending | Pending |

Require native locked builds, tests, service lifecycle, offline upgrade, rollback and data-preservation evidence per cell. A local library test cannot certify a platform.

## Phase 1 remediation regressions

Run the locked workspace suite on stable and exact 1.85.0, then repeat with INM_HEALTH_SECS=0. Run the scheduler subset with all three runtime overrides invalid. Scheduler fixtures construct Config directly. Only child commands receive environment changes.

Use paused Tokio time for the 600-second staggered reproduction, four competing tasks, differing periods, 256 registrations with 16 active slots, large jumps and shutdown reconciliation. Advance past both timers together, including late errors. Test completion just before the deadline, at equality and after it. Joining a previously completed job late must preserve its result.

Run `cargo test --release --workspace --locked` for executable regressions. Use private FIFO fixtures with kill and mkfifo, no shell. Keep blocked readers open without draining until the tested child exits. Use separate recovery tests to observe delivery errors and queue overflow. Check SIGINT and SIGTERM after reader loss, closed CLI streams, pending tasks, termination during active work and cleanup on test unwind. Capture at most 64 KiB per conventional CLI stream, draining excess. Conventional command waits and forced cleanup each have a five-second limit. The intentional pressure observation lasts 13 seconds. Test output paths and child reaping independently of the logger's own diagnostics.
