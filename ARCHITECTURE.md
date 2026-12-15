# INM-MONITOR architecture

Phase 1 implements a local engine and shared observation types. See the [implementation boundary](docs/CORE_ENGINE.md) for current behavior. The remaining platform design below describes future requirements. The project is independent of the INMAPP BGP Engine and shares no code, runtime or database with it.

## Dependency direction

The only Cargo edge is inm-server → inm-core. Server owns the scheduler, process uptime sampling, local identity, configuration, tracing and executable entry point. The single Tokio executor coalesces periodic demand and polls for cancellation. A separate bounded stderr worker never owns scheduler state. [ADR 0005](docs/DECISIONS/0005-runtime-bounds.md) specifies fairness, deadlines and shutdown. Core stays dependency-free. The following planned components are logical modules until extraction has a real consumer. Arrows indicate permitted imports. [ADR 0002](docs/DECISIONS/0002-dependency-boundaries.md) specifies every direct edge.

```text
server / agent / CLI  →  selected services and implementations
API / storage         →  domain  →  core
readers / delivery    →  domain and transport
network               →  transport  →  security  →  core
infrastructure        →  core
```

The domain owns storage and delivery ports. Security owns outbound authorization. Only transport can perform outbound I/O. Composition roots inject capabilities and own Tokio lifetimes. The agent omits panel readers and server storage. The Clap CLI manages local operations. Keep SQLx, Axum and concrete adapters outside domain code.

## Data flow

A scheduler budgets work per source. Collectors emit typed observations with source and vantage, scope, timestamp, interval, unit and availability reason. Separate observed time from ingestion time. Reject invalid units and quarantine clock skew. Counter resets start a fresh interval. Gaps remain unknown through rollups and UI display.

Bound both bytes and item count at ingestion. Coalesce pending gauges under load, record dropped intervals and reserve capacity for transitions. A single SQLite writer batches samples in short transactions. Index by source, metric and time. Persist incident state and outbox entries atomically. PostgreSQL uses the same repository contracts and migration tests. Deduplicate retries by source, enrollment epoch and sequence.

Start with seven days of raw data and 90 days of hourly min, max, sum, count and expected count. Aggregate before pruning in bounded batches. Cap series cardinality and disk use. At high water stop admitting new series and surface degraded coverage. Reuse pooled connections. On shutdown cancel scheduling, drain with a deadline, checkpoint pending durable work and report losses.

## Linux and capacity

Read CPU deltas including steal and iowait from /proc/stat, loadavg, uptime, meminfo for available RAM and swap, diskstats for I/O, net/dev for RX/TX, errors and drops, the scoped socket metrics below. Use statvfs for filesystem usage and /sys for available temperatures. Limit process statistics to configured services without arguments or environment. Optional systemd, Docker and firewall readers require scoped read access. Never grant the daemon a privileged container socket.

Compare sustained CPU, memory, disk, link and connection pressure against configured limits and recent trends. Require known link capacity for utilization. Join core health and aggregate user or connection growth only for a confirmed matching host and time window. Recommend a specific resource review with supporting intervals and missing signals. Registered users alone cannot establish overload.

## Web and publication

Phase 11 plans React, TypeScript, Tailwind and Apache ECharts. Use English LTR and Persian RTL, light and dark themes with reduced-motion aware transitions. Bound history queries and reconnect live streams using cursors. Separate local, panel and node views. Link restriction evidence and capacity trends to incidents, reports, alert styles and security settings.

Publish only approved service summaries through a separate public projection without internal IDs, targets, humorous text or raw events. Administrators control placements, names, local sanitized logos and banners, HTTPS links, priority, enablement and validity dates. Resolve active placements by priority then stable ID. Empty placement shows YOUR BRAND HERE with [@aqabolbol](https://t.me/aqabolbol). Optional counters retain aggregate impressions and clicks only. No executable ads, tracking requests or referrers. Optional signed central feeds expire and carry no outbound installation identifiers, credentials, user data or metrics.

## Linux socket metric contract

These definitions are planned. For each kernel row scope by host, boot, network namespace identity and address family. Read /proc/net in the selected namespace only. Require readable files or a complete permitted NETLINK_SOCK_DIAG dump (INET_DIAG, TCP, one family per request). Missing permissions, unsupported fields, interrupted dumps and inaccessible namespaces produce unavailable samples. Never assume host visibility from a container or elevate privileges automatically.

G means instantaneous gauge in the stated unit. Replace on each valid snapshot and break trends on scope change or gap. C means cumulative kernel counter in the stated unit. On first read, reset, decrease, reboot, namespace replacement or gap establish a new baseline without a rate. Compute deltas only across comparable valid intervals. Each row inherits these availability and reset rules.

| Identifier | Required source and scope | Kind and unit | Meaning and limit |
|---|---|---|---|
| tcp.sockets_in_use | sockstat TCP inuse (v4), sockstat6 TCP6 inuse (v6) | G sockets | Kernel in-use accounting, no established-state guarantee |
| tcp.established | TCP diagnostic dump, ESTABLISHED | G sockets | Local established endpoints, both ends may be local |
| tcp.by_state | Same dump grouped by kernel state | G sockets per state | Snapshot may race transitions, retain unknown states separately |
| tcp.listening | Same dump, LISTEN | G sockets | Listening endpoints, not unique ports or proof of reachability |
| tcp.time_wait | Same dump, TIME_WAIT | G records | Closing records, exclude from active totals. Avoid shared sockstat tw counts |
| udp.sockets_in_use | sockstat UDP inuse or sockstat6 UDP6 inuse | G sockets | Bound or otherwise accounted UDP sockets, no TCP-style establishment |
| udp.datagrams_in | UDP MIB InDatagrams | C datagrams | Delivered locally, excludes undelivered traffic |
| udp.datagrams_out | UDP MIB OutDatagrams | C datagrams | Local sends, no peer receipt guarantee |
| udp.receive_errors | UDP MIB InErrors | C errors | Receive failures, may overlap buffer errors |
| udp.send_buffer_errors | UDP MIB SndbufErrors | C errors | Transmit buffer failures only, no general send error total inferred |
| vpn.active_connections | Documented aggregate core API capability, scoped by core instance and reported node/family coverage | G vendor-defined connections | Require known version and semantics. Break series on restart or scope change. Unavailable without capability |

UDP MIB uses snmp Udp paired header/value rows for IPv4 and snmp6 Udp6-prefixed keys for IPv6. Count a dual-stack socket once under its kernel family. Never sum state projections with their parent. Deduplicate shared host/container namespaces by host, boot and namespace identity per sample. Keep unspecified family aggregates, overlapping panel scopes and kernel observations separate. A missing family makes a requested combined total incomplete.

## Failure boundaries

[Outbox limits and degradation](docs/ALERT_POLICY.md) govern the writer. Atomic transition persistence applies only while a transaction can commit. Keep a bounded volatile fallback, signal gaps independently of the database and reserve disk headroom before admitting low-priority work. The agent spool has its own budget and cannot consume the transition reserve.

## Experimental dashboard process

The deployment includes a local HTTPS presentation process in web/dashboard.py. It owns private browser sessions, a bounded SQLite read model and scheduled CLI orchestration. It calls a fixed Rust binary without a shell. Rust remains the sole monitoring and outbound authorization implementation. No domain crate depends on Python. This interim bridge is limited to loopback and does not replace the target Axum service. See [validation and migration limits](docs/PHASE_15.md).
