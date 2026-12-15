# Optional sources · [فارسی](EXTERNAL.fa.md)

From a dedicated private directory run `inm-monitor external checks.toml`. No daemon or privileged installation required. This is a one-shot read and connection check for local tools, or an import check for reports. A successful import says nothing about the current availability of a remote provider.

```toml
[[source]]
id = "edge"
kind = "blackbox"
file = "edge.prom"
max_age_secs = 120

[[source]]
id = "local-link"
kind = "ethtool"
interface = "eth0"
max_age_secs = 60
```

Use 1–16 distinct lowercase ASCII IDs (digits and hyphens allowed, 1–32 bytes). Keep the directory mode 0700. Use the same working directory and stable IDs across invocations. Each line of output is JSON with source, kind, origin, status, check time, next eligible check and optional sample. Times are Unix seconds. A fresh zero is a reading. Stale, unavailable and rate-limited results have no sample. Exit 1 indicates incomplete checks or invalid settings. Retry by invoking again after next_check. One attempt per ID per invocation, serialized directory lock, 30 seconds minimum between attempts, doubling through 480 seconds on repeated failures. Limits persist across process restarts in external-rate.json. No automatic retries or background polling.

## Fixture-tested formats

Each kind accepts a local file. Only the first three also support direct checks by omitting file and supplying the listed option. Absolute helper paths, cleared environment, 3 second timeout per tool and 64 KiB output cap. Binaries must be trusted, installed separately and usable by the service account. No live upstream verification here.

| kind | Input contract and retained measurement |
|---|---|
| zabbix | [zabbix_get](https://github.com/zabbix/zabbix/blob/HEAD/man/zabbix_get.man) agent.ping result 1. Set allow_loopback=true for a plaintext local-only check on 127.0.0.1 port 10050. No remote Zabbix access |
| ethtool | [Linux ethtool](https://git.kernel.org/pub/scm/network/ethtool/ethtool.git/) C locale Speed in Mb/s. Set interface for local execution |
| vnstat | [vnStat JSON](https://github.com/vergoh/vnstat/blob/HEAD/src/dbjson.c) v2, one interface, updated timestamp and cumulative RX bytes. Set interface for local execution |
| node_exporter | [Node Exporter](https://github.com/prometheus/node_exporter) text exposition with one unlabelled node_memory_MemAvailable_bytes sample |
| blackbox | [Blackbox Exporter](https://github.com/prometheus/blackbox_exporter) single-target text exposition with probe_success 0 or 1 |
| ioda | One [outage event](https://github.com/InetIntel/ioda-api/blob/HEAD/src/Entity/OutagesEvent.php) with numeric score and Unix from/until |
| ooni | [Unpartitioned aggregation](https://github.com/ooni/backend/blob/HEAD/api/tests/integ/test_aggregation.py) result.anomaly_count divided by positive measurement_count |
| ris, routeviews | [bgpreader](https://github.com/CAIDA/libbgpstream/blob/HEAD/tools/bgpreader.c) element lines for one project, count announcement and withdrawal update elements. Oldest event determines freshness |
| fping | [Count output](https://github.com/schweikert/fping/blob/HEAD/doc/fping.pod) one numeric address and space-separated RTTs or dashes, loss fraction |
| mtr | [JSON report](https://github.com/traviscross/mtr/blob/HEAD/ui/report.c) last reported hop loss fraction, which may be an intermediate router |
| traceroute | Numeric Linux traceroute output, number of responding hop rows. Existing active trace checks stay separately authorized |
| iperf3 | [Final JSON](https://github.com/esnet/iperf/blob/HEAD/src/iperf_api.c) end.sum_sent.bits_per_second. No bandwidth test is started |

Supply only trusted local snapshots, at most 512 KiB, regular files with no final symlink. Publish atomically and preserve measurement time as modification time, including the end of the OONI aggregation window. Never touch old files to refresh them. Use max_age_secs from 1 to 86400. Filesystem metadata cannot authenticate provenance. Avoid network filesystems and special mounts because file reads can stall. Only selected numeric summaries are emitted. Keep raw reports private. Never submit individual user records. Evidence from a feed cannot establish local filtering, a route change or a server outage by itself.

No third-party programs, datasets or upstream code are bundled. Operators retain responsibility for upstream terms and redistribution notices, including Zabbix AGPL, Prometheus Apache-2.0, GPL utility licenses and the separate IODA, OONI, RIS and RouteViews data conditions. Automated upstream downloads and public redistribution are unsupported.

## Direct checks on the integration branch

The following extends the snapshot contracts above. Omit file and configure exactly one mode. For fping, mtr or traceroute set target to one approved literal IP. Private addresses require allow_private=true. For iperf3 also set allow_bandwidth=true to enable an explicit one-second TCP test requesting 1 Mbit/s on port 5201, at most once per hour per stable source ID and directory. Use a dedicated test peer. Helpers have four seconds for completion or sixteen for path reports. Missing programs, privileges or incompatible output yield unavailable. Use trusted OS binaries only. Isolate helpers with OS egress policy.

For direct HTTPS reads supply a trusted, explicitly authorized report endpoint. Example for Node Exporter behind TLS (replace the documentation address and name).

```toml
[[source]]
id="memory"
kind="node_exporter"
max_age_secs=60
feed={host="export.example",ip="192.0.2.1",port=443,path="/metrics"}
```

TLS 1.2+, literal pin, six-second limit, HTTP/1.0, status 200, no redirects, compression, proxy or chunked transfer. Maximum 8 KiB headers and 512 KiB body. Never put secrets in paths. Serve only current reports. Fetch time measures receipt, not underlying measurement age. For blackbox use a fixed approved target at the exporter. Never delegate arbitrary target selection. OONI requires a flat aggregate, IODA one event and RIS/RouteViews a single project BGPStream feed. These are operator-configured contracts, not native live ingestion from provider archives. Only lab fixtures have been tested.
