# Verification strategy

Run the four [workspace checks](../README.md) on pushes and pull requests. Current coverage checks the standalone default. Future suites must distinguish deterministic fixtures from measured production data.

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
