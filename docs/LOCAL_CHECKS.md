# Experimental Linux checks

Use a trusted local configuration and run the binary without privileges. Start with configs/inm-monitor.toml, remove the empty targets assignment and append a grant for each operator-authorized service. Each grant schedules one local outbound job. No network target is enabled by default.

```toml
[[targets]]
name = "web"
group = "international"
protocol = "https"
ip = "192.0.2.1"
host = "example.invalid"
port = 443
interval_secs = 60
deadline_secs = 5
```

Replace the documentation address and name before use. Up to 32 targets share the scheduler's registered and concurrent limits. Reserve an uptime slot. Use unique 1–32 character lowercase ASCII names with digits or hyphens. Group is domestic or international, assigned by the operator. Interval 10–3600 s, deadline 1–60 s up to the interval. Trace requires at least 300 s. The exchange reserves 50 ms for result handling. The scheduler cutoff remains authoritative. INFO outbound events carry observation time, family, group, error and freshness lifetime in seconds. Use only within two periods capped at 300 seconds. A timeout or missing event supplies no current success.

- tcp uses a numeric IP and nonzero port. http and https also require host and request HEAD /, require a 2xx status and limit headers to 8192 bytes. No redirects, proxies, bodies or compression. HTTPS requires verified hostname and chain using the local OpenSSL trust store, TLS 1.2 or newer and reports verified leaf expiry on success.
- dns specifies a resolver address and port and queries host over UDP. Require a matching transaction, question and direct compressed IN A answer within 512 bytes. CNAME chains, truncation and other encodings are unsupported. No answer is used as a destination grant.
- icmp and trace use port zero and omit host. Optional Linux iputils ping sends three numeric echo requests. Report losses out of three, min/mean/max RTT in microseconds and mean absolute difference between successive received RTTs as jitter. Fewer than two replies leave jitter unavailable. Optional Linux traceroute uses numeric ICMP mode, one query per hop up to 12 and reports responding hop count only. This is diagnostic evidence, never proof of service availability. Missing helpers or privileges can make collection unavailable. Install neither automatically.

The operator explicitly pins each literal address, protocol and port. Set allow_private=true only for an authorized local or private endpoint. Keep metadata access and unauthorized routes blocked independently at the host. DNS names never determine routing. The config must be protected from untrusted writers. Restart to replace grants. Child tools use fixed paths and argument schemas, no shell, a cleared environment, capped output, kill-on-drop and Tokio child reaping. OS process scheduling and cleanup are best effort. No bandwidth tests or inbound assessment.

## Build and ownership

Linux builds require pkg-config, OpenSSL development headers, linker and CA roots. The server owns typed targets and injects bounded closures in place of static function pointers. The network module consumes only transport operations. Security issues immutable endpoint grants. Transport owns sockets, TLS and diagnostic execution. Core has no dependencies. The Linux tests use ephemeral loopback sockets and an ephemeral certificate. Denied loopback makes these tests fail.

## Local infrastructure

Run `inm-monitor snapshot` for one read-only diagnostic. Run on the main host for host visibility. Inside a container, procfs, network namespace, root filesystem and cgroup views may differ. The CLI performs synchronous local reads outside the scheduler. Use a trusted local Linux mount namespace. Kernel filesystem calls have no universal wall-clock bound.

CPU and interface deltas use a roughly 250 ms sample. Busy excludes idle, steal and iowait. Basis points (bp) divide by 100 for percent. A decreasing counter, zero denominator or unavailable input invalidates the dependent value. Compare counters only within one boot, namespace and device lifetime. A device replaced under the same name within the sample can invalidate rates. Do not aggregate virtual links, block devices or partitions. Disk sectors are kernel 512-byte units. Root utilization uses free blocks and reports nonprivileged available space separately. RAM usage uses MemAvailable. Swap without capacity has no usage percentage.

Read at most 256 KiB per proc file and expose up to 128 devices per class. TCP state counts are namespace-scoped proc table snapshots, separate from the planned complete socket diagnostic dump. UDP socket gauges and datagram counters remain independent. Missing or oversized sources invalidate the corresponding summaries. Counts include no VPN identity inference. The snapshot reports age over five seconds as stale. FD usage includes the enumeration descriptor. The optional fixed systemctl query reports multi-user.target activity on systems with a local manager socket. Socket presence alone does not establish Docker or systemd health. No container API access or process arguments.

## Diagnose a bounded outbound evidence window

Run `inm-monitor diagnose FILE` with a trusted UTF-8 TOML file (16 KiB, up to 48 pairs). The CLI works on operator-curated observations. It has no automatic storage or correlation feed. Each [[evidence]] table must describe one comparable series with these fields.

| Field | Contract |
|---|---|
| target, observer, operator, path | Stable labels, 1–48 ASCII letters, digits, dot, underscore or hyphen. Use unknown for unconfirmed independence. A target identifies one exact service and family in the cohort. Use the literal IPv4 address only when the cohort contains a single service on that IP for address hypotheses. |
| group, protocol | domestic or international. dns, tcp, http, https, icmp, trace or throughput |
| at, interval | UTC Unix seconds for current round and spacing in whole seconds (1–300). Previous must be exactly one interval earlier. Missing rounds must be explicit. |
| previous, current | ok, missing, failed, tls (HTTPS handshake failure), route_change (trace evidence) or slow (throughput evidence). Use missing for unsupported, invalid or ambiguous data. Never infer slow from connection latency. |
| controlled, baseline | Boolean attestations. Set controlled only after verifying measurement health, direction, comparable paths and the applicable controls in the [decision table](NETWORK_DIAGNOSTICS.md). Set baseline only with documented prior reachability and comparable historical coverage meeting that table. |

Use one comparable scope per invocation. Collapse common providers and observers before assigning labels. The command cannot verify these operator assertions. Keep original records for every input, including independent throughput or route evidence. No active bandwidth testing. Expire either round after two intervals capped at 300 seconds. A single recovery observation does not close an incident. Output includes the comparison set, conflicts and alternatives. Degradation applies to the measured cohort only. No high confidence, inbound diagnosis, automated changes or definitive blocking claim. Numeric IPv6 address-specific inference is deferred.

## Capacity

Use `inm-monitor capacity` or `inm-monitor capacity configs/capacity.toml`. Two consecutive snapshots must complete within five seconds. Only values meeting a configured integer percentage threshold (1–100 inclusive) in both samples produce a bottleneck candidate. One breach is transient. Unknown dimensions remain insufficient. These short intervals cannot prove long-term saturation or establish an upgrade size. Confirm findings across representative load periods before acting.

Set interface and link_bps together only for a named interface with a known symmetric full-duplex budget. Compare the larger RX or TX rate with that budget. Set established_limit only for a known local established TCP endpoint budget covering both IP families. Ratios above 100% indicate a budget exceedance or a misconfigured denominator. No TCP count is interpreted as users. The optional panel argument requires same_host_panel=true and operator confirmation that the summary is current and covers this host alone. A failed requested panel read exits with an error. Rerun without the panel for local diagnosis. Active share and user counts supply context only. No account count triggers an upgrade.

## Temporary VPS trial

For non-production Ubuntu 22.04/24.04 or Debian 12/13, use an unprivileged account with Git, Rust 1.85.0 via rustup, a C toolchain, pkg-config, libssl-dev and CA roots already installed. Platform coverage is unverified. No firewall, service or VPN changes are needed.

```bash
umask 077
trial=$(mktemp -d)
git clone --branch phase-7/experimental-distributed --single-branch https://github.com/AbolfazlMollazadeh/INM-MONITOR.git "$trial/source"
cd "$trial/source"
cargo +1.85.0 build --release --locked
bin="$trial/source/target/release/inm-monitor"
"$bin" config print-default > "$trial/local.toml"
"$bin" config validate --config "$trial/local.toml"
"$bin" doctor
"$bin" snapshot
"$bin" capacity configs/capacity.toml
"$bin" run --config "$trial/local.toml" --set health_secs=5
```

Stop the foreground process with Ctrl+C. To test outbound monitoring, replace targets = [] in the temporary TOML with a grant from the example above using an actual authorized endpoint. Validate again and run in the foreground. With real evidence and a reviewed [panel configuration](PANEL_COMPATIBILITY.md), optional commands are

```bash
"$bin" diagnose "$trial/evidence.toml"
"$bin" panel "$trial/panel.toml" < "$CREDENTIALS_DIRECTORY/panel-token"
"$bin" capacity "$trial/same-host.toml" "$trial/panel.toml" < "$CREDENTIALS_DIRECTORY/panel-token"
```

Use a pre-existing, access-restricted credential source outside the trial. For cleanup stop the process, run `cargo clean` inside the trial checkout, leave the directory and remove only the temporary directory printed by `printf '%s\n' "$trial"` after inspecting its contents.
