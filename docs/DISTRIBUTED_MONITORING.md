# Distributed observations · [فارسی](DISTRIBUTED_MONITORING.fa.md)

```text
Iran agent ─────────┐
International agent ├── mutual TLS → receiver → local nodes / compare
Other agent ────────┘
Standalone → local snapshot, outbound checks and optional panel summary
```

Example: install central outside Iran and [enroll](AGENT.md) iran1 on a VPN host. Central listens on 127.0.0.1:9443 by default. To expose ingestion deliberately, write a specific local interface address and port before starting it. No network management endpoint exists.

```bash
cd "$HOME/.local/share/inm-monitor"
read -rp 'Authorized local IP:port (IPv6 in brackets): ' endpoint
printf '%s\n' "$endpoint" >listen
inm-monitor receiver
```

Use independent ingress restrictions and a dedicated private route. One connection at a time with a three-second I/O deadline makes this unsuitable for unrestricted Internet exposure. There are 64 node slots, 240 attempts/minute globally and 30/minute per IP and per identity. Shared NAT can hit this ceiling. Administrative file operations require a trusted local filesystem. Registry locking can cause transient failures. Retry later. The local file-backed registry retains the last two batches and sequence checkpoint per enrolled certificate, no long-term history. A duplicate last batch gets the same acknowledgment without advancing contact. Older sequences are rejected.

Agents read config.toml and agent.toml in the private working directory. Every 30 seconds collect local observations, with up to eight configured [targets](LOCAL_CHECKS.md), each on a multiple of 30 seconds, combined deadline at most 12 seconds. Optional service checks cover multi-user.target only. A 64 KiB length-prefixed JSON batch carries at most 256 readings. Each inherits node, source, provenance, restart epoch and persistent sequence. Sequence plus metric identifies a reading within the epoch. UTC timestamps use Unix seconds. Uploads are sequential, at least three seconds apart after acknowledgment. Failures back off from two seconds to 120 seconds plus up to 25.5% random jitter. Local sampling continues. Spool bounds are 1–128 batches, 131072–8388608 bytes (half for atomic replacement, excluding filesystem overhead) and 60–86400 seconds. Expiration and overflow drop oldest batches with observation accounting on maintenance. Disk failure can stop the agent. Restore space and check status. No unbounded retries in memory.

A stale link after 90 seconds means no recent new batch. Check observation timestamps independently. Replay cannot establish current health. No link state proves IP blocking. For comparison, map operator-confirmed service identities to named targets in a separate file and run `inm-monitor compare comparison.toml` on central.

```toml
[[series]]
node = "iran1"
name = "web"
target = "service1"
operator = "unknown"
path = "unknown"
controlled = false
inbound = false
```

Repeat for each observer. Add real local [[evidence]] pairs using [the Phase 4 schema](LOCAL_CHECKS.md). Only consecutive 30-second agent observations from the same epoch qualify. Confirm independent paths, controls and endpoint equivalence manually. Use inbound=true only for an external observer explicitly targeting that service. Two independent failed paths with controls and no successful counterexample can support moderate service failure. No intent or definitive restriction is inferred. Agents can misreport. Longer intervals, gaps or missing controls can leave evidence insufficient.
