# Performance budgets

These workloads remain unmeasured. The [Phase 1 idle smoke test](CORE_ENGINE.md) covers a local engine without an agent, database or API.

| Profile | Workload | Target |
|---|---|---|
| Agent idle | One enrolled agent, TLS heartbeat every 30 seconds, no collection jobs | Peak sampled RSS below 15 MiB and mean CPU below 1% of one logical CPU |
| Backend light | SQLite, one local host, 20 series every 15 seconds, one loopback summary request per second, no agents | Peak sampled RSS below 64 MiB |

For each architecture use a dedicated Linux VM with two vCPUs and 2 GiB RAM. Record CPU model, kernel, OS, compiler, revision, lockfile hash, configuration and storage. Build locked release binaries. Use a fresh database and separate load generator. Warm up five minutes, sample every second for 30 minutes and repeat three times from clean state.

Read VmRSS from /proc/PID/status in KiB and divide by 1024. Compute CPU as 100 times the change in user plus system ticks divided by CLK_TCK and monotonic elapsed seconds. Record worst run, per-run means, peaks, gaps and errors. Reject incomplete runs. Report separately a 24-hour soak with blocked delivery and slow storage, including queue depth, disk growth, dropped observations and drain time.

## Memory interpretation

Record current VmRSS, arithmetic mean and maximum of valid one-second RSS samples in MiB. Separately record process VmHWM from /proc/PID/status at warm-up boundary, end and before controlled exit. It covers process lifetime including startup and may capture spikes missed by sampling. Report missing values explicitly. Use fresh processes and distinguish restarts. VmSize measures virtual mappings, not physical consumption. Report allocator version, retained arenas and fragmentation separately where observable. RSS growth alone cannot prove a leak.

When available record isolated cgroup v2 memory.current, memory.peak, memory.events and memory.stat including file cache and anonymous memory. Report membership and limits. These include charges beyond a single process. Do not substitute them for process RSS. Keep the original sampled targets and report transient peaks separately.

## Proposed API budgets

Unbenchmarked configurable defaults for one process. Enforce all applicable limits simultaneously using bounded local counters, semaphores and deadlines without Redis. Use rolling 60-second quotas by authenticated principal or enrolled node plus source IP, and IP for anonymous clients. Apply a shared admission ceiling before authentication. Bound identity tracking to 4096 active buckets with expiry and a shared overflow quota. Do not reset active budgets under churn.

| Operation | Per client / global per minute | Request / response cap | Deadline | Concurrent client / global |
|---|---|---|---|---|
| Authentication | 5 per account and IP / 30 | 8 KiB / 8 KiB | 5 s | 1 / 1 |
| Dashboard | 60 / 300 | 16 KiB / 256 KiB | 3 s | 4 / 16 |
| Published status | 30 / 180 | 0 body / 32 KiB | 2 s | 2 / 8 |
| History | 10 / 40 | 8 KiB / 512 KiB | 5 s | 1 / 2 |
| Export | 1 / 3 | 8 KiB / 8 MiB streamed | 30 s | 1 / 1 |
| Agent ingest | 30 / 240 | 128 KiB / 4 KiB | 3 s | 1 / 4 |
| Live stream opens | 5 / 30 | 4 KiB / 32 KiB per frame | 5 s handshake | 2 / 16 |

Limit all connections to 64 globally and eight per source, 24 active HTTP requests and two expensive operations across history, export and password hashing. Keep 16 KiB maximum headers, ten-second idle HTTP timeout, 32 KiB streaming chunks and a 128 KiB queue per live client. Limit streams to one update per second, 30 seconds idle and 15 minutes lifetime with cursor reconnect. Disconnect slow readers. Cap agent batches at 256 observations, pagination at 100 rows, history at seven raw or 90 rolled-up days and 5000 points total, exports at 90 days and 50,000 points. Enforce decoded and wire sizes. Require bounded database scans and cancellation on deadline or disconnect.

Reject malformed ranges and excessive requested result sizes with 400, large bodies with 413 and quotas with 429 and Retry-After. Return 503 on global overload or expired execution budgets. Refuse excess connections before allocation. Terminate incomplete streams visibly without a success marker. Never silently truncate observations or acknowledge rejected ingestion. These limits serialize costly password work, bound response buffering and align ranges with retention. Validate against memory, fairness and latency under mixed workloads before raising them.

## Local engine comparison

The [remediation measurements](PHASE_1_REMEDIATION.md) compare independent idle processes on a shared Linux host. Repeat the 32-second release smoke test and a 600-second run after one second of warm-up. For the latter sample seconds 0 through 600 inclusive. Record RSS, VmHWM, threads and descriptor counts from procfs, CPU tick deltas and signal-to-reap latency. Record at least 24 supervised starts and stops. Evaluate logging loss separately with full and disconnected pipes. Expect one additional worker and descriptor under [ADR 0005](DECISIONS/0005-runtime-bounds.md). The queue payload ceiling excludes allocator overhead, the worker stack and the kernel pipe. Do not extrapolate the uptime-only workload to agent or backend targets.

Procfs VmHWM decreased during repeated measurements on the shared Linux host. Keep the maximum observed value and report decreases separately. Neither the final field nor periodic RSS sampling reliably establishes the true lifetime peak. Use the isolated build and pre-launch SHA-256 from benchmarks/idle.py for idle comparisons.
