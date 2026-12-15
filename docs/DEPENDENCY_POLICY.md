# Dependency policy

Phase 0 used only the standard library. See the [Phase 1 dependency review](CORE_ENGINE.md) for current choices. Commit Cargo.lock. Before adding a dependency document its owner, maintenance, transitive cost, feature set, license compatibility with AGPL-3.0 and removal path. Disable defaults where practical. Review build scripts, native libraries and unsafe code. Check RustSec advisories with cargo audit and license/source policies with cargo deny before releases. Track exceptions with owner, reason and expiry.

Tokio and Tracing now support the server runtime. Planned choices include Axum, Serde for wire contracts, SQLx with SQLite by default and optional PostgreSQL, and Clap for the larger management CLI. Keep web build dependencies separate. No required Docker, Zabbix Server, Prometheus Server, Redis or Kubernetes.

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

## Phase 1 transitive inventory (libc is also direct)

[Direct dependency decisions](CORE_ENGINE.md) explain why each external facility is required. The following packages are selected by upstream manifests for those facilities. There is no independent application requirement for them. Prefer removing the parent feature over replacing an indirect implementation with custom code. The server maintainer should repeat this review on lockfile changes. Features reflect the full locked metadata including test and non-Linux paths. A resolved package need not be linked into the Linux binary.

- **OS** Platform bindings and signal registration. Review platform changes and unsafe internals.
- **Compiler** Macro parsing and expansion. Review compiler compatibility and build-time code execution.
- **Config** TOML grammar, representation and data model. Check parsing limits and malformed inputs.
- **Events** Tracing registry and initialization. Check retained state and event disclosure.
- **Async** Pinned future projection. Review generated unsafe boundaries with Tokio updates.

| Package | Version | License | Declared Rust | Features | Review group |
|---|---|---|---|---|---|
| cfg-if | 1.0.5 | MIT OR Apache-2.0 | 1.32 | none | OS |
| equivalent | 1.0.3 | Apache-2.0 OR MIT | 1.6 | none | Config |
| errno | 0.3.15 | MIT OR Apache-2.0 | 1.56 | default, std | OS |
| hashbrown | 0.17.2 | MIT OR Apache-2.0 | 1.85.0 | none | Config |
| indexmap | 2.15.0 | Apache-2.0 OR MIT | 1.85 | std | Config |
| lazy_static | 1.5.1 | MIT OR Apache-2.0 | Undeclared | none | Events |
| libc | 0.2.191 | MIT OR Apache-2.0 | 1.65 | default, std | OS |
| pin-project-lite | 0.2.19 | Apache-2.0 OR MIT | 1.37 | none | Async |
| proc-macro2 | 1.0.107 | MIT OR Apache-2.0 | 1.71 | default, proc-macro | Compiler |
| quote | 1.0.47 | MIT OR Apache-2.0 | 1.71 | default, proc-macro | Compiler |
| serde_core | 1.0.230 | MIT OR Apache-2.0 | 1.71 | alloc, std | Config |
| serde_derive | 1.0.230 | MIT OR Apache-2.0 | 1.71 | default | Compiler |
| serde_spanned | 1.1.3 | MIT OR Apache-2.0 | 1.85 | alloc, serde, std | Config |
| sharded-slab | 0.1.7 | MIT | 1.42.0 | none | Events |
| signal-hook-registry | 1.4.9 | MIT OR Apache-2.0 | 1.26 | none | OS |
| syn | 3.0.10 | MIT OR Apache-2.0 | 1.71 | clone-impls, default, derive, full, parsing, printing, proc-macro | Compiler |
| thread_local | 1.1.10 | MIT OR Apache-2.0 | 1.63 | none | Events |
| tokio-macros | 2.7.2 | MIT | 1.71 | none | Compiler |
| toml_datetime | 0.7.5+spec-1.1.0 | MIT OR Apache-2.0 | 1.76 | alloc, serde, std | Config |
| toml_parser | 1.1.7+spec-1.1.0 | MIT OR Apache-2.0 | 1.85 | alloc, std | Config |
| toml_writer | 1.2.0+spec-1.1.0 | MIT OR Apache-2.0 | 1.85 | alloc, std | Config |
| tracing-core | 0.1.37 | MIT | 1.71.0 | std | Events |
| unicode-ident | 1.0.27 | (MIT OR Apache-2.0) AND Unicode-3.0 | 1.71 | none | Compiler |
| windows-link | 0.2.1 | MIT OR Apache-2.0 | 1.71 | none | OS |
| windows-sys | 0.61.2 | MIT OR Apache-2.0 | 1.71 | Win32, Win32_Foundation, Win32_System, Win32_System_Diagnostics, Win32_System_Diagnostics_Debug, default | OS |
| winnow | 0.7.15 | MIT | 1.65.0 | none | Config |
| winnow | 1.0.5 | MIT | 1.65.0 | none | Config |

## Descriptor safety review

The server now depends directly on [libc 0.2.191](https://crates.io/crates/libc/0.2.191) for O_NONBLOCK and O_NOCTTY. Standard OpenOptionsExt accepts flags without defining their target-specific values. Avoid hard-coded platform numbers. Use only constants with safe standard APIs. Remove this edge if equivalent safe standard options become available. Server maintainers must review flag portability and the upstream compiler/platform detection script on upgrades.

The direct edge requests no features. Existing signal dependencies already enable default and std. No added transitive packages, build scripts, procedural macros or version changes. Rust floor 1.65, MIT OR Apache-2.0. The official registry checksum is `65cd87c9a6d60536580b316ad985726104730a5151c99845f2490428ef91240a`. See [the remediation review](PHASE_1_REMEDIATION.md) for the advisory snapshot, license checks and compiler evidence.

## Local transport

Server owns OpenSSL 0.10.82 and tokio-openssl 0.6.5 (Apache-2.0 OR MIT where offered, otherwise Apache-2.0), defaults off. Standard Rust lacks verified async TLS and X.509 expiry. Use the system TLS library and operator-maintained trust store. Review openssl-sys native bindings, build discovery via pkg-config, compiler tooling, foreign-types and macros on updates. Tokio adds net, process and io-util for cancellable sockets and supervised fixed helpers, bringing mio, socket2, bytes and platform bindings. Removing this boundary requires a replacement verified transport. Keep native security updates and distribution notices in the release review.

The server uses rustix 1.1.6 (Apache-2.0 with LLVM exception or Apache-2.0 or MIT, std and fs only, defaults off) for a safe statvfs interface absent from std. Review linux-raw-sys, platform ABIs and filesystem semantics on upgrade. Removing it requires an equivalent reviewed free-space API.

Panel readers own Serde 1.0.230 (std, derive) and serde_json 1.0.157 (std) with defaults disabled, MIT or Apache-2.0. Standard Rust has no typed JSON decoder. Review derive macros, numeric parsing, memchr, itoa and zmij on upgrade. Keep pre-parse limits, strict fields and redacted errors when replacing readers.

The interim dashboard uses the distribution Python 3.10+ standard library with SQLite and OpenSSL. Its plain browser assets have no build-time npm dependencies. Browser tests in CI use Playwright 1.51.0 in a disposable environment. Neither the browser nor the test runner ships with the application. Review system libraries separately from Cargo.lock and keep the OS patched.
