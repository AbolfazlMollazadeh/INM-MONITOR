# Panel compatibility

Planned means a requested target. Under investigation means identity or contract review is open. Implemented requires a working reader and contract tests. Verified additionally requires passing integration tests against a documented upstream version with recorded date, authentication method, capabilities and limitations. No version, authentication flow or endpoint is approved yet.

| Requested name | State | First review question |
|---|---|---|
| X-UI | Under investigation | Which upstream and release line defines the baseline? |
| 3X-UI | Under investigation | Compare identity with the Sanaei label |
| MHSanaei / Sanaei variants | Under investigation | Resolve aliases and fork divergence before assigning a reader |
| Rebecca | Planned | Confirm canonical project and API documentation |
| Pasarguard | Planned | Identify supported releases and authorization scopes |
| Marzneshin | Planned | Check whether node summaries are available |
| Marzban | Planned | Confirm aggregate-only statistics access |
| Hiddify Manager | Planned | Separate manager capabilities from client functionality |
| Remnawave | Planned | Check version and read-only access contracts |
| Alireza X-UI | Under investigation | Compare fork contract with X-UI releases |
| S-UI | Planned | Identify upstream and version discovery mechanism |
| H-UI | Planned | Confirm project identity and API owner |
| Generic API adapter | Planned | Define a constrained aggregate schema without scripting |

Before writing any reader, record canonical upstream URL, license, official API references, version ranges, authentication and least privileges, permitted calls, units and response fields. Share a reader across aliases only after contract comparison and version-specific integration tests.

The SDK should discover identity, version and capabilities before reading a requested subset. Unknown versions fail closed. Return typed values with source, time and units or explicit unsupported, denied, stale or failed state. Preserve measured zero. Distinguish total, active, online, disabled and expired users, aggregate traffic and rates, active connections, inbound and protocol health, core health/version, panel version and connected node health.

Allow only documented read operations and necessary authentication. Never mutate users or retrieve subscriptions, UUIDs, private keys, individual configurations or personal data. Reject integrations requiring user records to compute counts. Apply [outbound and credential controls](THREAT_MODEL.md).
