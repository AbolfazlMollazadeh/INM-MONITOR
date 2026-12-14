# Phase 1 local core engine

Local implementation only. Review and publication remain pending. The [deployment design](DEPLOYMENT_MODES.md) still governs future modes. This build requires no agent, per-node registration, root, database or listener. It measures its own process uptime. It cannot assess connectivity, inbound reachability, VPN service health or host capacity.

## Build and operate

Use Linux with a linker, stable Rust, rustfmt and Clippy. See [workspace checks](../README.md). Fetch the locked dependencies before going offline. Build with `cargo build --workspace --release --locked`. The binary is `target/release/inm-monitor`.

```sh
inm-monitor --help
inm-monitor --version
inm-monitor config print-default
inm-monitor config validate --config configs/inm-monitor.toml
inm-monitor doctor
INM_LOG_LEVEL=debug inm-monitor run --set health_secs=5
```

Help, version and print-default ignore runtime configuration. Print-default emits the embedded [example](../configs/inm-monitor.toml) verbatim. Validate, doctor and run accept one optional --config FILE and repeated --set key=value pairs after the command. No implicit file search. Use only a trusted local regular UTF-8 TOML file of at most 16 KiB. No interpolation, executable tasks, credentials or nested settings. File syntax, keys and types are checked first. Environment overrides then CLI assignments replace values before range checks. Last CLI assignment wins. Override strings are literal shell arguments without TOML quoting. Invalid integer syntax fails immediately.

| Key | Default | Accepted values | Environment override |
|---|---|---|---|
| mode | standalone | standalone only. remote-panel and distributed explicitly unsupported | none |
| instance | INM-MONITOR | Nonblank, up to 96 UTF-8 bytes, alphanumerics, spaces, dot, underscore and hyphen. Visible in logs | INM_INSTANCE |
| log_level | info | error, warn, info, debug, trace | INM_LOG_LEVEL |
| max_tasks | 64 | 1–256 registered tasks | none |
| max_concurrent | 4 | 1–16 and at most max_tasks | none |
| deadline_secs | 10 | 1–300 whole seconds per invocation | none |
| shutdown_secs | 10 | 1–60 whole seconds for draining | none |
| health_secs | 30 | 1–3600 whole seconds between uptime samples and reports | INM_HEALTH_SECS |
| os_release_path | /etc/os-release | /etc/os-release or /usr/lib/os-release | none |

Exit 0 means the command succeeded or the service drained normally. Exit 2 indicates invalid arguments, configuration, unsupported modes or rejected configuration limits. Exit 1 indicates startup, registration, runtime or shutdown failure. Fixed error messages avoid raw arguments, source lines and environment dumps. Only the three named environment variables are read for settings.

Doctor validates settings, prepares the runtime, registers both termination handlers and exercises a timer. It reports OS PRETTY_NAME, kernel release, build architecture, PID, application version, UTC start in Unix seconds and monotonic uptime. Optional identity fields can be unavailable without failing the runtime check. Hostname is read locally but only its availability is displayed. The provider reads the selected OS release file and kernel osrelease and hostname in /proc/sys/kernel. No machine ID is collected. PRETTY_NAME parsing handles ordinary quoted and unquoted values without shell evaluation.

## Runtime and dependency boundary

[ADR 0004](DECISIONS/0004-local-runtime.md) records execution and signal decisions. The only internal edge is inm-server → inm-core. Both forbid unsafe code. [ADR 0002](DECISIONS/0002-dependency-boundaries.md) remains the planned import matrix. The server composition root owns the small CLI, runtime, internal health and local identity. These modules need no separate package or outbound I/O. There is no domain service, transport or adapter implementation.

A single current-thread Tokio runtime starts after validation, logging setup and identity collection. It registers termination handlers and one compiled task, process.uptime. The scheduler moves from Starting to Running or Degraded, then Stopping and Stopped. Unrecoverable startup or shutdown errors report Failed. SIGINT and SIGTERM set a shared atomic flag. A sleeping 200 ms timer checks the flag independently of the measurement interval. This avoids busy waiting and works where socketpair sends are denied. On detection stop dispatch, abort active futures, then join them under the drain deadline. No detached workers are allowed.

A bounded vector holds task IDs, monotonic deadlines and one active handle ID each. Initial phases spread across the interval by golden-ratio spacing. The first task runs immediately. The next wake is the earliest due time or health report. A rotating cursor breaks ties. Each due slot can start once. Count older elapsed slots as missed, skip occupied or capacity-blocked slots and advance directly along the original schedule. No catch-up queue or automatic retries. A JoinSet caps active executions. Timeouts drop the future. Failure and timeout counts are disjoint. A cancelled join increments cancellation accounting. Failures do not kill other tasks.

Defaults allow a small future local set with four concurrent futures and ten-second deadlines. Caps limit scan cost and work retained per wake. Only registered entries consume task storage. The bounds are design choices, not throughput guarantees. Tasks must yield and be cancellation-safe. Async deadlines cannot preempt blocking code, an unresponsive filesystem or a blocked synchronous stderr sink. Run with a draining log consumer. Signal detection adds timer and scheduling latency before the drain budget begins.

INFO reports internal scheduler state, monotonic uptime, registered and running counts, successful, failed, timed-out, missed and cancelled executions and the last task error. Health reports are snapshots and may precede the same interval's sample. Incomplete host identity or a task's latest failure degrades health. A subsequent valid measurement clears that task's failure flag, preserving historical counters. Missed slots remain explicit counters. DEBUG includes observation facts and TRACE records dispatch. WARN marks incomplete identity or the first failure of a streak. ERROR marks fatal exits. Structured key-value output uses stderr without a retained history.

## Observation semantics

An observation carries a process-local sequence ID, static source and metric names, SystemTime observation instant, scope, provenance, unit, availability and freshness. A future durable identity requires an additional source epoch. Wall time records UTC instants independent of scheduling. Values are unsigned 64-bit counts or finite f64 readings with explicit units of seconds, bytes, count or ratio. Real zero survives. Stale, unavailable, unsupported and failed values never produce a current reading. Freshness is supplied by the producer. No historical storage, buffered samples, wire serialization or diagnostic rules exist yet.

## Direct external dependencies

Defaults disabled throughout. Versions and declared compiler floors come from locked Cargo metadata. The owner of inm-server reviews each upgrade under the [dependency policy](DEPENDENCY_POLICY.md). The command grammar uses std rather than adding a CLI framework for six commands.

| Locked dependency | License | Rust floor | Enabled features | Need and review boundary |
|---|---|---|---|---|
| Tokio 1.54.2 | MIT | 1.85 | rt, macros, time and test-only test-util | Standard futures lack a timer executor and JoinSet. Review timer fairness, cancellation and procedural macro updates. No network or multithread features |
| signal-hook 0.4.6 | MIT OR Apache-2.0 | 1.66 | none | Safe Unix signal registration is absent from std. Review registry and libc updates and verify both signals in restricted environments |
| toml 0.9.12+spec-1.1.0 | MIT OR Apache-2.0 | 1.76 | parse, std, serde | std lacks a TOML grammar. Table and Value require serde support. Review parser limits and compatibility on upgrade. Never display raw parse errors |
| tracing 0.1.44 | MIT | 1.65 | std | Structured event fields and levels beyond plain stderr. Review field disclosures and enabled instrumentation |
| tracing-subscriber 0.3.23 | MIT | 1.65 | fmt | Formats and filters tracing events without a custom subscriber. Review buffering and output defaults. No environment filter |

The lockfile pins indirect versions. Inspect target-specific activation with `cargo tree --locked -e features`. Removing a dependency requires replacing its listed service and rerunning signal, configuration and compiler tests. No external service is required. Advisory and license audits remain release gates.

## Local verification and limitations

Run the README checks, release build and exact 1.85.0 locked tests and build. The Linux integration tests use a fixed kill invocation only in the harness to signal their own child. Scheduler tests use paused Tokio time. No public internet, root or panel is required by the tests. The suite covers configuration precedence and validation, host fixtures, observation validity, timing, saturation, failure recovery, CLI and process termination. The example round-trips through print-default and validation. There is no coverage claim for future collectors or remote agents.

Final local validation on stable 1.100.1 and exact 1.85.0 passed 23 tests each (3 core, 14 server, 6 CLI integration, 0 ignored, 0 doctests). Stable formatting, locked Clippy with warnings denied, locked debug and release builds and the minimum compiler locked debug build passed. These results apply to the code tree identified below.

### Idle smoke measurement

Run `python3 benchmarks/idle.py` from the workspace root after the locked release build. Python is optional benchmark tooling. The script starts the default engine without environment overrides, waits one second, samples procfs once a second for 32 seconds, sends SIGTERM and waits with a hard cleanup fallback.

Measured on the Phase 1 working tree based on 80bff158575629389c41307a3174099342608241, staged tree 96d905f34244cd1b3a2be4fc1ca27c85e91f279e before documentation changes. Stable rustc 1.100.1, release profile, Debian 13 x86_64, Linux 6.18.64. Three CPUs in affinity, cgroup quota two CPUs, memory limit 8 GiB with 1,726,234,624 bytes in use at start. Host MemAvailable 9,467,420 KiB.

| Metric | Observed |
|---|---|
| Executable | 1,289,688 bytes, SHA-256 749eb3b55b0c58eac849f4c16ce12d0c9c46a2c20cb64f635a3ce01274a24a84 |
| Elapsed | 32.0014 seconds, 32 samples |
| Minimum, mean and peak sampled RSS | 1,664 KiB each |
| Maximum observed process VmHWM | 1,664 KiB |
| CPU | One user plus system tick at 100 Hz, about 0.03125% of one logical CPU |
| Threads | One at every sample |
| SIGTERM to observed exit | 214.14 ms, exit 0 |
| Final accounting | Two completed samples, zero failures, timeouts, misses or cancellations |

One short shared-container run has coarse tick resolution and sampling error. Shutdown timing includes parent scheduling and wait overhead. The [performance budgets](PERFORMANCE_BUDGET.md) require different workloads. This result cannot demonstrate production backend or agent compliance.
