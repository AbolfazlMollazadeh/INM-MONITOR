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

## Toolchain and workflow changes

Choose Rust 1.85.0 as the oldest stable edition 2024 compiler to minimize upgrade requirements. Require exact-version locked tests and builds to justify this floor independently of edition support. Members inherit rust-version. Latest stable tracks compiler, formatter and lint changes. Investigate regressions before accepting updates. Record exact compiler versions for release builds.

For each update review manifest and lockfile diffs including transitive features, build scripts, licenses, advisories and compiler requirements. Prefer compatible maintained releases. If the floor must rise, document the reason and migration impact in a reviewed change, update workspace metadata, README and CI together and rerun both toolchains. Never silently raise it through lockfile churn.

Use full commit IDs for actions. Resolve a release in its official repository, compare its commit with the proposed pin, inspect the release diff, bundled code, runtime, permissions and credential handling before updates. Record the tag beside each pin. Review both jobs together and require fresh workflow evidence before publication.
