# Trust boundaries and required controls

Protect administrator authority, panel secrets, measurement integrity and private topology. Treat browser input, upstream APIs, DNS answers, agent payloads, notification destinations and feeds as untrusted.

| Boundary | Risk | Required controls |
|---|---|---|
| Browser → Axum | Account takeover and forged changes | Argon2id with unique salts, rate limits per account and origin, role checks, random server-side sessions with rotation and idle/absolute expiry, Secure HttpOnly SameSite cookies, origin and CSRF token checks |
| Content → browser | Script injection or disclosure | Strict typed schemas, length limits, output escaping, restrictive CSP, no raw HTML, separate allowlisted public DTOs |
| Service → storage | Credential disclosure | Parameterized SQL, authenticated encryption per credential with unique nonce and record binding, versioned key outside database in protected systemd credentials, encrypted backups and tested rotation |
| Agent → ingest | Impersonation, replay, exhaustion | Certificate-bound source ID, scoped grants, durable sequence window per enrollment epoch, freshness limits allowing declared offline batches, payload and rate quotas |
| Daemon → host | Privilege escalation | Dedicated unprivileged user, read-only system paths, narrow writable directories, NoNewPrivileges, no arbitrary shell or remote commands |
| Operator → audit log | Secret leakage or undetected changes | Record actor, time, action, result and opaque object ID for access, policy, enrollment and lifecycle changes. Restrict log access and retention. Allowlist fields before tracing. Exclude tokens, headers, bodies, sensitive URLs and VPN identities. |

## Outbound request policy

Apply one policy to panels, probes, redirects, notifications and feeds. Only administrators may approve an exact destination, purpose, transport and port. Canonicalize parsed hosts and IPv4/IPv6 addresses including mapped forms. Reject ambiguous addresses, userinfo, unsupported schemes and unsolicited proxy settings. Deny metadata destinations, link-local, multicast and unspecified addresses unconditionally. Deny private and loopback by default. Permit a named private service or local panel only with an explicit scoped address and port grant. Never grant a whole subnet implicitly.

Resolve at connection time and require every answer to satisfy policy. Connect to the validated address while preserving the original hostname for certificate and hostname verification. Check the peer and invalidate pooled connections on policy changes. Disable redirects. Enforce egress filtering independently, bound response and decompressed sizes and enforce deadlines. Fail closed if policy or TLS validation fails. Keep panel secrets scoped to the approved origin and out of responses, diagnostics and alerts.

A compromised enrolled host can still misreport its own data. Preserve provenance, require corroboration and allow revocation. A compromised server account may access live decrypted secrets. Minimize token permissions and rotate after suspected compromise.

## Recovery, resource limits and disclosure

[Credential lifecycle](DECISIONS/0003-credential-lifecycle.md) governs key isolation, authenticated records, crash-safe migration and operator recovery. Treat database backups and key archives as separate trust domains. Loss of required keys disables credential use. Never fall back to plaintext.

Apply the [API budgets](PERFORMANCE_BUDGET.md) before expensive parsing, hashing, queries and output allocation. Enforce client, endpoint and global limits together. Trust forwarded identity only from explicitly configured proxies. Reject unbounded requests. Isolate health reporting from user work.

Treat outbound message construction as a separate authorization decision. Apply the [destination field policy](ALERT_POLICY.md) at enqueue and before transmission. Revoke queued disclosure on policy change. Never serialize internal events, upstream payloads, headers or secret-bearing errors into messages. Public status and sponsor surfaces cannot read the private event store directly.
