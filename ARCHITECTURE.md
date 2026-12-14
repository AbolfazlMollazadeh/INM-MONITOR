# INM-MONITOR architecture

Phase 0 establishes one library. Everything below beyond inm-core is a design constraint for later phases. The project is independent of the INMAPP BGP Engine and shares no code, runtime or database with it.

## Dependency direction

Names below omit the inm- prefix. Extract a crate only when its first real consumer exists. Dependencies flow down this table. Siblings communicate through contracts in lower layers.

| Layer | Responsibility |
|---|---|
| server, agent, cli | Compose services, own Tokio task lifetimes and shutdown. Agent selects only collectors and transport. Clap CLI manages local operations. |
| api, telegram, panel-adapters, integrations | Axum endpoints and Serde projections, delivery transport, versioned panel readers, optional external readers |
| network, infrastructure, storage, security | Authorized measurements, Linux counters, SQLx repositories, identity and outbound policy enforcement |
| restrictions, intelligence, alerts, toxic, sponsors, panel-sdk | Pure evidence rules, capacity analysis, incident transitions, localized rendering, placement rules, read-only contracts |
| core | Dependency-free shared values including deployment mode. No I/O or runtime types. |

Define storage and delivery ports at the consuming domain boundary. Inject implementations at startup. Domain rules never import SQLx, Axum or individual adapters. Transport code must use the shared security boundary before outbound I/O.

## Data flow

A scheduler budgets work per source. Collectors emit typed observations with source and vantage, scope, timestamp, interval, unit and availability reason. Separate observed time from ingestion time. Reject invalid units and quarantine clock skew. Counter resets start a fresh interval. Gaps remain unknown through rollups and UI display.

Bound both bytes and item count at ingestion. Coalesce pending gauges under load, record dropped intervals and reserve capacity for transitions. A single SQLite writer batches samples in short transactions. Index by source, metric and time. Persist incident state and outbox entries atomically. PostgreSQL uses the same repository contracts and migration tests. Deduplicate retries by source, enrollment epoch and sequence.

Start with seven days of raw data and 90 days of hourly min, max, sum, count and expected count. Aggregate before pruning in bounded batches. Cap series cardinality and disk use. At high water stop admitting new series and surface degraded coverage. Reuse pooled connections. On shutdown cancel scheduling, drain with a deadline, checkpoint pending durable work and report losses.

## Linux and capacity

Read CPU deltas including steal and iowait from /proc/stat, loadavg, uptime, meminfo for available RAM and swap, diskstats for I/O, net/dev for RX/TX, errors and drops, sockstat and sockstat6 for TCP/UDP counts. Use statvfs for filesystem usage and /sys for available temperatures. Limit process statistics to configured services without arguments or environment. Optional systemd, Docker and firewall readers require scoped read access. Never grant the daemon a privileged container socket.

Compare sustained CPU, memory, disk, link and connection pressure against configured limits and recent trends. Require known link capacity for utilization. Join core health and aggregate user or connection growth only for a confirmed matching host and time window. Recommend a specific resource review with supporting intervals and missing signals. Registered users alone cannot establish overload.

## Web and publication

Phase 11 plans React, TypeScript, Tailwind and Apache ECharts. Use English LTR and Persian RTL, light and dark themes with reduced-motion aware transitions. Bound history queries and reconnect live streams using cursors. Separate local, panel and node views. Link restriction evidence and capacity trends to incidents, reports, alert styles and security settings.

Publish only approved service summaries through a separate public projection without internal IDs, targets, humorous text or raw events. Administrators control placements, names, local sanitized logos and banners, HTTPS links, priority, enablement and validity dates. Resolve active placements by priority then stable ID. Empty placement shows YOUR BRAND HERE with [@aqabolbol](https://t.me/aqabolbol). Optional counters retain aggregate impressions and clicks only. No executable ads, tracking requests or referrers. Optional signed central feeds expire and carry no outbound installation identifiers, credentials, user data or metrics.
