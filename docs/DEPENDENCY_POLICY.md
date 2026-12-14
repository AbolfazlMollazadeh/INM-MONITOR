# Dependency policy

Phase 0 uses stable Rust and the standard library only. Commit Cargo.lock. Before adding a dependency document its owner, maintenance, transitive cost, feature set, license compatibility with AGPL-3.0 and removal path. Disable defaults where practical. Review build scripts, native libraries and unsafe code. Check RustSec advisories with cargo audit and license/source policies with cargo deny before releases. Track exceptions with owner, reason and expiry.

Future choices are Tokio, Axum, Serde, SQLx with SQLite by default and optional PostgreSQL, Clap and Tracing. Keep web build dependencies separate. No required Docker, Zabbix Server, Prometheus Server, Redis or Kubernetes.

All external integrations are planned only. Review official APIs or command documentation, data terms, licensing, authentication, rate limits and tested versions first.

| Purpose | Optional candidates |
|---|---|
| Host and service observations | Zabbix Agent 2, Prometheus Node Exporter, Blackbox Exporter |
| Connectivity context | IODA, OONI |
| Routing context | RIPE RIS, RouteViews |
| Host utilities | fping, MTR, iperf3, ethtool, vnStat |

Require explicit enablement, bounded execution, fixed argument schemas and no shell interpolation. Missing integrations leave core operation intact.
