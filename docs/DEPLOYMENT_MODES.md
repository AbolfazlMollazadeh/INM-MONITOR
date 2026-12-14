# Planned deployments

| Profile | Where measurements originate | Limits |
|---|---|---|
| A · Standalone, default | Built-in collectors and probes on the VPN host, plus optional local panel API | No agent, extra VPS or per-node registration required. External inbound status unknown. |
| B · Remote panel | Read-only panel API from the central server | Display only disclosed capabilities. Central host counters and outbound tests cannot describe the panel host. |
| C · Distributed | Central service anywhere, including outside Iran, with optional Iranian or international agents | Label observations by location. An absent heartbeat means stale data. |

For C, an administrator assigns a location and issues a short-lived single-use enrollment grant. An agent generates its own key, verifies the server and exchanges the grant for a scoped client certificate. Use outbound mutual TLS and periodic heartbeats. Mark stale after three missed periods. Buffer observations in a bounded private disk spool until durable acknowledgment. Back off with jitter, replay oldest first and record gaps on expiry or overflow. Revocation blocks reconnect. Local collection remains independent.

## Operator workflow

[Neo-Uptime's README](https://github.com/neoauroraproject/Neo-Uptime#readme) illustrates the convenience of a short Linux setup, tunnel status together with latency and traffic, and a recurring management menu with separate data retention choices. INM-MONITOR plans a verified local Bash bootstrap and a persistent Clap menu. Show planned changes and return to the menu with the outcome of each action.

```text
inm-monitor
01. Install INM-MONITOR
02. Install Monitoring Agent
03. Update
04. Configure VPN Panels
05. Manage Monitoring Nodes
06. Configure Network Monitoring
07. Configure External Integrations
08. Configure Telegram
09. Configure Alert Mode
10. Configure Domain and TLS
11. Manage Services
12. System Diagnostics
13. View Logs
14. Backup and Restore
15. Reset Admin Credentials
16. Uninstall - Keep Data
17. Uninstall - Purge Data
00. Exit
```

Detect AMD64 or ARM64 and check os-release for Ubuntu 22.04/24.04 or Debian 12/13 before writes. Validate configuration and ports, create a dedicated systemd account and bind locally by default. Repeat installs reconcile owned files only. Preserve VPN configurations, firewall rules and security services. Require local authorization for admin recovery and invalidate sessions. Preview affected paths and require explicit confirmation for destructive actions including restore and purge. See [release policy](RELEASE_POLICY.md) for update handling.
