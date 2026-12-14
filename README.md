# INM-MONITOR

**Monitor. Detect. Understand.**

An independent open-source project in the INMAPP ecosystem for network and infrastructure intelligence. The planned Rust platform combines local Linux measurements with optional VPN panel summaries and distributed observations to help operators investigate outages and capacity pressure.

**Phase 0** provides a Rust library defining deployment modes, design documents and CI. There is no runnable monitoring service or installer yet.

## Build and test

Use stable Rust with the 2024 edition, rustfmt, Clippy and a system linker. From the repository root run

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --workspace --locked
```

## Design guide

- [Roadmap](ROADMAP.md), [architecture](ARCHITECTURE.md), [first decision](docs/DECISIONS/0001-foundation.md)
- [Deployment and management](docs/DEPLOYMENT_MODES.md), [diagnostics](docs/NETWORK_DIAGNOSTICS.md), [panel matrix](docs/PANEL_COMPATIBILITY.md)
- [Alert policy](docs/ALERT_POLICY.md), [optional Persian messages](docs/TOXIC_MODE.md)
- [Security](SECURITY.md), [threat model](docs/THREAT_MODEL.md), [performance targets](docs/PERFORMANCE_BUDGET.md)
- [Contributing](CONTRIBUTING.md), [tests](docs/TEST_STRATEGY.md), [dependencies](docs/DEPENDENCY_POLICY.md), [releases](docs/RELEASE_POLICY.md)

GNU [AGPL-3.0](LICENSE). See [name and branding guidelines](TRADEMARK.md).

The minimum supported Rust version (MSRV) for this foundation is 1.85.0. CI uses current stable for the checks above and a separate minimum-version job. With rustup, run `cargo +1.85.0 test --workspace --locked` and `cargo +1.85.0 build --workspace --locked` to reproduce the minimum check. See the [remediation record](docs/PHASE_0_REMEDIATION.md) for local evidence and deferred verification.
