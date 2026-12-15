# INM-MONITOR · [فارسی](README.fa.md)

**Monitor. Detect. Understand.**
[Experimental packages and verification](docs/CANDIDATE.md) · [Upgrade and rollback](CHANGELOG.md)

[Optional external checks and report imports](docs/EXTERNAL.md) · [Private dashboard](docs/DASHBOARD.md) · [Telegram](docs/TELEGRAM.md)

![Live local overview](docs/screenshots/overview.png)

[Private web installation](docs/INSTALL.md#private-web-trial) · [Compatibility](docs/PANEL_COMPATIBILITY.md) · [Validation limits](docs/PHASE_15.md)


An independent open-source project in the INMAPP ecosystem for network and infrastructure intelligence. The experimental Rust platform combines local Linux measurements with optional VPN panel summaries and distributed observations to help operators investigate outages and capacity pressure.

**Experimental development branch.** See [local checks](docs/LOCAL_CHECKS.md) for outbound configuration and build prerequisites. The Linux executable validates configuration, checks local prerequisites, schedules process uptime observations and reports internal health. Standalone is the default. No separate agent is required. Read-only panel summaries expose only reported API metrics.

[One-command and manual installation, menu, logs, updates and removal](docs/INSTALL.md) · [Secure enrollment](docs/AGENT.md) · [Iran-to-international deployment](docs/DISTRIBUTED_MONITORING.md) · [@aqabolbol](https://t.me/aqabolbol)

```text
Local Linux → standalone engine → snapshot / capacity
Panel API → verified HTTPS → aggregate summary
Optional agents → mutual TLS → receiver → nodes / compare
```

Run inm-monitor interactively for the bilingual menu. Select 14 to switch languages. Local testing covers Debian 13 AMD64 only. Keep the receiver private and use encrypted disks. This experimental build is not a production release.

**Verified locally** on x86_64 Linux with stable Rust and Rust 1.85.0. See the [core engine guide](docs/CORE_ENGINE.md) for test evidence, the idle smoke measurement and limitations. Hosted CI evidence for Phase 0 does not cover this branch.

**Experimental commands** include explicit outbound monitoring, Linux snapshots, evidence-file diagnosis, five [fixture-tested aggregate readers](docs/PANEL_COMPATIBILITY.md) and local capacity checks. See the [temporary VPS trial](docs/LOCAL_CHECKS.md#temporary-vps-trial). No live panel compatibility is claimed.

[Experimental alerts](docs/INCIDENTS.md) are available. [Public status](docs/PUBLIC.md) and [sponsorship](docs/SPONSORS.md) require opt-in.

## Build and test

Install the OpenSSL development headers, pkg-config and CA certificates before building. Use stable Rust with the 2024 edition, rustfmt, Clippy and a system linker. From the repository root run

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --workspace --locked
```

## Try the engine

```sh
cargo build --workspace --release --locked
target/release/inm-monitor --help
target/release/inm-monitor config validate --config configs/inm-monitor.toml
target/release/inm-monitor doctor
target/release/inm-monitor run --set health_secs=5
```

Stop with Ctrl+C. No root privileges, account, agent or network connection are needed to run it. Linux integration tests use kill and mkfifo for isolated process and logging fixtures. See the [remediation evidence](docs/PHASE_1_REMEDIATION.md) for the bounded logging policy, saturation results and remaining limitations.

## Design guide

- [Roadmap](ROADMAP.md), [architecture](ARCHITECTURE.md), [first decision](docs/DECISIONS/0001-foundation.md)
- [Deployment and management](docs/DEPLOYMENT_MODES.md), [diagnostics](docs/NETWORK_DIAGNOSTICS.md), [panel matrix](docs/PANEL_COMPATIBILITY.md)
- [Alert policy](docs/ALERT_POLICY.md), [optional Persian messages](docs/TOXIC_MODE.md)
- [Security](SECURITY.md), [threat model](docs/THREAT_MODEL.md), [performance targets](docs/PERFORMANCE_BUDGET.md)
- [Contributing](CONTRIBUTING.md), [tests](docs/TEST_STRATEGY.md), [dependencies](docs/DEPENDENCY_POLICY.md), [releases](docs/RELEASE_POLICY.md)

GNU [AGPL-3.0](LICENSE). See [name and branding guidelines](TRADEMARK.md).

The minimum supported Rust version (MSRV) for this workspace is 1.85.0. CI uses current stable for the checks above and a separate minimum-version job. With rustup, run `cargo +1.85.0 test --workspace --locked` and `cargo +1.85.0 build --workspace --locked` to reproduce the minimum check. See the [remediation record](docs/PHASE_0_REMEDIATION.md) for local evidence and deferred verification.
