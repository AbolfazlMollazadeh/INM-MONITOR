# 0002 · Outbound authority and dependency direction

Accepted design. A layer shared by security and collectors left peer dependencies ambiguous. Use the exhaustive direct import matrix below. Each row permits only the listed internal edges. Names denote modules, not a requirement for separate crates. Only core exists today as inm-core.

| Component | Direct imports | Responsibility |
|---|---|---|
| core | — | Deployment vocabulary and shared observation values only |
| domain | core | Restrictions, capacity, incidents, localized rendering, sponsors, panel SDK and consumer-owned repository and delivery traits |
| security | core | Authorization request, grant and denial contracts, policy implementation, identity and secrets |
| transport | security, core | Sole outbound executor, including DNS, TLS and connection pools |
| network | transport, core | Schedule measurements and interpret authorized results |
| infrastructure | core | Local kernel and scoped read-only host observations |
| storage | domain, transport, core | SQLx repositories, SQLite writer and future PostgreSQL |
| readers | domain, transport, core | Versioned panel adapters and optional integrations |
| delivery | domain, transport, core | Telegram, webhooks and agent upload |
| api | domain, security, core | Inbound Axum handlers and Serde projections |
| server | api, readers, delivery, storage, network, infrastructure, transport, security, domain, core | Central composition and standalone scheduling |
| agent | network, infrastructure, delivery, transport, security, core | Collector composition with bounded spool and upload only |
| cli | transport, security, core | Local configuration and lifecycle composition |

Domain submodules depend on values or consumer-owned traits, never on concrete readers, SQLx, delivery or roots. No root imports another. Security never imports transport, probes or domain implementations. Keep scoped contracts beside their owners. Split modules only with review of compilation, reuse or isolation needs.

Transport asks security for an opaque, purpose-bound grant before any outbound operation and validates it through connect, reuse and revocation. Include resolver traffic under explicit resolver policy. Apply the [outbound policy](../THREAT_MODEL.md) to probes, uploads, downloads, feeds, outbound database connections and external tools too. Clients receive narrow operations, never an unrestricted socket or arbitrary URL executor. Drivers or helpers unable to enforce the policy must remain local-only or disabled. Independent OS egress restrictions remain necessary because import rules alone cannot enforce runtime isolation.

Review manifest edges, module imports and outbound dependencies on every extraction. Reject unlisted edges, cycles and direct client creation outside transport. Future tests must exercise deny, revocation and cancellation across all purposes.
