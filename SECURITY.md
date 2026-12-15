# Security policy

Phase 0 has no supported production release. Treat the controls in the [threat model](docs/THREAT_MODEL.md) as release requirements.

Report sensitive issues through GitHub's private vulnerability reporting option if enabled. If unavailable, request a private contact from the maintainer without disclosing details publicly. Include affected revision, impact and sanitized reproduction conditions. Exclude credentials, live targets and personal records.

Maintainers should acknowledge privately, assess affected releases, coordinate fixes and regression tests, then publish an advisory with mitigations and fixed versions. Revoke exposed credentials immediately. Review dependencies before each release.

The experimental dashboard requires a private operating-system account, a fingerprint-verified local HTTPS certificate and SSH forwarding. Use the same port locally and remotely. Do not expose the HTTP server directly or trust arbitrary forwarded headers. Public status paths require explicit operator approval. Keep the CA signing key offline. Reconnect read-only panels after process restart. The Telegram bot token is a restricted local file. Protect it using encrypted storage. Stop the service and revoke upstream credentials after suspected compromise. [Current review](docs/PHASE_15.md).
