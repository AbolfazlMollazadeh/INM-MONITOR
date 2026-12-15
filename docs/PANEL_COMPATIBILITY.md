# Panel compatibility

Planned means a requested target. Under investigation means identity or contract review is open. Implemented requires a working reader and contract tests. Verified additionally requires passing integration tests against a documented upstream version with recorded date, authentication method, capabilities and limitations. Fixture-tested means local parser and transport fixtures only. Live-verified requires the integration evidence above. Unsupported versions fail closed. Unavailable describes a missing response or metric.

| Requested name | State | First review question |
|---|---|---|
| X-UI | Under investigation | Which upstream and release line defines the baseline? |
| 3X-UI | Fixture-tested | MHSanaei 3.12.0, monitor scope |
| MHSanaei / Sanaei variants | Under investigation | Canonical MHSanaei is the 3X-UI row, other forks pending |
| Rebecca | Planned | Confirm canonical project and API documentation |
| Pasarguard | Fixture-tested | 5.6.0 system summary |
| Marzneshin | Fixture-tested | 0.1.0 users summary |
| Marzban | Fixture-tested | 0.8.4 aggregate route only |
| Hiddify Manager | Planned | Separate manager capabilities from client functionality |
| Remnawave | Fixture-tested | 3.4.11 system stats |
| Alireza X-UI | Under investigation | Compare fork contract with X-UI releases |
| S-UI | Fixture-tested | alireza0 1.6.11 sing-box status through a GET-only gateway, after RC1 |
| H-UI | Planned | Confirm project identity and API owner |
| Generic API adapter | Fixture-tested | Operator-provided aggregate-v1 contract only |

Before writing any reader, record canonical upstream URL, license, official API references, version ranges, authentication and least privileges, permitted calls, units and response fields. Share a reader across aliases only after contract comparison and version-specific integration tests.

The SDK should discover identity, version and capabilities before reading a requested subset. Unknown versions fail closed. Return typed values with source, time and units or explicit unsupported, denied, stale or failed state. Preserve measured zero. Distinguish total, active, online, disabled and expired users, aggregate traffic and rates, active connections, inbound and protocol health, core health/version, panel version and connected node health.

Allow only documented read operations and necessary authentication. Never mutate users or retrieve subscriptions, UUIDs, private keys, individual configurations or personal data. Reject integrations requiring user records to compute counts. Apply [outbound and credential controls](THREAT_MODEL.md).

## Experimental contracts

Reviewed the official [Marzban v0.8.4 source and license](https://github.com/Gozargah/Marzban/tree/v0.8.4) (AGPL v3), [system router](https://github.com/Gozargah/Marzban/blob/v0.8.4/app/routers/system.py), [schema](https://github.com/Gozargah/Marzban/blob/v0.8.4/app/models/system.py), [bearer dependency](https://github.com/Gozargah/Marzban/blob/v0.8.4/app/models/admin.py) and [counting logic](https://github.com/Gozargah/Marzban/blob/v0.8.4/app/db/crud.py). Only GET /api/system with an already issued bearer. Require version 0.8.4. Counts can be admin-scoped. The 24-hour seen count can be global. Never interpret it as current online users. Traffic represents system uplink and downlink totals. Never request user or inbound configuration endpoints. Do not supply unrestricted administrator credentials. Use an independently restricted read-only gateway where upstream permissions are broader.

Run `inm-monitor panel FILE` with a separate panel TOML and a private nonterminal token stream ending at EOF. Never put tokens on the command line, in the configuration or in version control. Maximum 4096 bytes including the final newline. The trusted local input producer must close promptly. Only one TLS GET, eight seconds for network I/O, no redirects or retries. Require HTTP 200 application/json with Content-Length, 8 KiB headers, 16 KiB body and no transfer or content encoding. No persistent token storage. No promise of secure memory erasure.

```toml
adapter = "marzban-0.8.4"
host = "panel.example.invalid"
ip = "192.0.2.1"
port = 443
allow_private = false
```

For the generic reader use adapter = "aggregate-v1" and supply path explicitly. The path must be a reviewed aggregate-only export owned by the operator. No generic upstream endpoint is assumed. Require a JSON object with schema equal to 1 and aggregate matching the strict Aggregate type in crates/inm-server/src/panel.rs. Every field is optional. Counts are unsigned, versions are three unsigned 16-bit integers and core_up is boolean. Protocol counts refer to inbounds. Missing capabilities print null. Never point this reader at raw user, subscription, configuration or credential endpoints. Restrict its token to this export alone. Fixture coverage tests parsing, rejected fields, framing and TLS separately. No end-to-end live panel has been verified.

## Additional aggregate contracts

The following three readers use the same private bearer transport. Upstream sources reviewed on the default branches. These are parser fixtures only. Pin the deployment independently. Marzneshin and Remnawave do not return their software version in these responses. The configured reader selects the expected schema. Unknown counts remain unavailable.

- pasarguard-5.6.0 uses [GET /api/system](https://github.com/Pasarguard/panel/blob/HEAD/app/routers/system.py) with system read. The [operator](https://github.com/Pasarguard/panel/blob/HEAD/app/operation/system.py) counts activity over two minutes. Expose seen_2m only. Verify version 5.6.0 from the response. AGPL-3.0.
- marzneshin-0.1.0 uses [GET /api/system/stats/users](https://github.com/marzneshin/marzneshin/blob/HEAD/app/routes/system.py) as a scoped admin. Keep reported_online distinct. Avoid combined system payloads containing usernames. [Prefix](https://github.com/marzneshin/marzneshin/blob/HEAD/app/routes/__init__.py). AGPL-3.0.
- remnawave-3.4.11 uses GET /api/system/stats with stats read. [Command schema](https://github.com/remnawave/backend/blob/HEAD/libs/contract/commands/system/get-stats.command.ts), [route map](https://github.com/remnawave/backend/blob/HEAD/libs/contract/api/routes.ts) and [controller](https://github.com/remnawave/backend/blob/HEAD/src/modules/system/system.controller.ts). onlineNow counts users. totalOnline under nodes counts nodes. AGPL-3.0-only.

Dashboard setup accepts one authorized endpoint at a time. Test and save in VPN panels. The secret stays in process memory until restart or removal. Enable panel=true before the first rule in the incident editor to collect regularly. Never put secrets in panel.toml. After restart reconnect manually. Keep credential issuance, CA signing and endpoint approval under operator control.

## Readers added after RC1

- 3x-ui-3.12.0 reads GET /panel/api/server/status on the approved TLS origin. Use a monitor-scoped bearer. [Monitor scope](https://github.com/MHSanaei/3x-ui/blob/HEAD/internal/web/controller/api.go), [request](https://github.com/MHSanaei/3x-ui/blob/HEAD/frontend/src/api/queries/useStatusQuery.ts), [status and version](https://github.com/MHSanaei/3x-ui/blob/HEAD/internal/web/service/server.go). Require panelVersion 3.12.0. Only Xray process state and strictly numeric three-part versions are retained. The canonical Sanaei upstream is the same project. GPL upstream.
- s-ui-1.6.11 reads GET /apiv2/status?r=sbd at a root base path using the Token header. Require an independently restricted GET-only gateway. [Route group](https://github.com/alireza0/s-ui/blob/HEAD/web/web.go), [header](https://github.com/alireza0/s-ui/blob/HEAD/api/apiV2Handler.go), [status selection](https://github.com/alireza0/s-ui/blob/HEAD/api/apiService.go). Only sing-box running is read, and maintenance suppresses the signal. Version must be pinned independently. Never request the sys, sessions or client data. GPL upstream.

These are two more parser contracts, not live verification. Use an operator-controlled gateway for non-root panel base paths. Neither reader infers online users or host utilization. The original X-UI and Alireza X-UI status methods differ. No session automation or user-list fallback is supported. Rebecca, H-UI, Hiddify Manager and unverified forks remain unavailable until their upstream identity, aggregate-only route, authentication and supported version are documented.
