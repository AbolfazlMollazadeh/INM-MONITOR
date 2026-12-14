# Performance budgets

These targets are unmeasured. Phase 0 has no server or agent executable.

| Profile | Workload | Target |
|---|---|---|
| Agent idle | One enrolled agent, TLS heartbeat every 30 seconds, no collection jobs | Peak sampled RSS below 15 MiB and mean CPU below 1% of one logical CPU |
| Backend light | SQLite, one local host, 20 series every 15 seconds, one loopback summary request per second, no agents | Peak sampled RSS below 64 MiB |

For each architecture use a dedicated Linux VM with two vCPUs and 2 GiB RAM. Record CPU model, kernel, OS, compiler, revision, lockfile hash, configuration and storage. Build locked release binaries. Use a fresh database and separate load generator. Warm up five minutes, sample every second for 30 minutes and repeat three times from clean state.

Read VmRSS from /proc/PID/status in KiB and divide by 1024. Compute CPU as 100 times the change in user plus system ticks divided by CLK_TCK and monotonic elapsed seconds. Record worst run, per-run means, peaks, gaps and errors. Reject incomplete runs. Report separately a 24-hour soak with blocked delivery and slow storage, including queue depth, disk growth, dropped observations and drain time.
