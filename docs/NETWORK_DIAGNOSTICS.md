# Measurement and diagnosis plan

Schedule only explicitly authorized service targets with configurable intervals, global and per-target concurrency limits, bounded queues, end-to-end deadlines and cancellation on shutdown or policy change. Skip overlapping runs and expose gaps. Active upload/download tests default off and require byte, rate and frequency limits.

Plan IPv4 and IPv6 observations for ICMP loss, latency and jitter, TCP, application-acknowledged UDP, DNS, HTTP(S), certificate expiry and verified TLS handshakes. UDP silence is ambiguous. Correlate MTU, traceroute and MTR observations with interface errors/drops, throughput, ASN and independent BGP data. Intermediate hop loss alone cannot establish endpoint loss.

## Evidence contract

Store raw outcomes separately from derived diagnoses. Include observation IDs, source, UTC timestamps, direction, protocol, region, baseline window, coverage, confidence, alternatives and rule revision. Compare like-for-like by vantage, target, time of day and address family. Exclude outages and gaps from healthy baselines and require minimum coverage before trend claims.

## Decision table

Use qualitative labels only. They are not calibrated probabilities. Every row inherits these gates. A round is one scheduled interval. Fresh means observed within two intervals capped at five minutes, with clocks aligned within one interval. Slower schedules need a reviewed freshness window before live inference. Compare simultaneous rounds and matching scopes. Offline replay can revise history only. Unknown location, invalid clock, failed collection, missing required controls or stale evidence invalidate the affected inference. Preserve the observation and reason.

- **Insufficient evidence** means prerequisites are missing or observations cannot be reconciled. Record unknown, never healthy.
- **Low confidence** permits a fresh isolated symptom only, without an inferred cause.
- **Moderate confidence** requires two consecutive fresh rounds satisfying the row including its controls.
- **High confidence** requires moderate evidence plus the independent confirmation listed below in the same window. Confidence concerns the observed scope only. Never infer intent. Limit restriction, throttling, censorship or DPI hypotheses to suspected at most moderate even with high confidence in a symptom.

Count targets by independent operation and hosting dependencies. Count observers by distinct collection systems and vantage networks. Different autonomous systems (ASes) support diversity but do not prove disjoint paths. Require evidence of separate transit for path independence. Collapse shared resolvers, gateways, providers and common failing infrastructure into one failure domain. Repeats show persistence only. Protocol variation isolates symptoms without adding observers. When independence is uncertain cap at low. On contradictory evidence split by time, path, family and protocol, downgrade one level and record counterexamples. Unresolved direct conflicts invalidate the combined conclusion.

In the table F means fresh. B means a historical baseline for the same service, vantage, address family and time band with at least seven comparable days and 90% valid expected coverage in each. Record exclusions against expected coverage. Live controls suffice where B is absent. Thresholds are proposed design defaults.

| Class | Moderate evidence and control | High confirmation | Window | Conflict, invalidation and alternatives |
|---|---|---|---|---|
| A Local outbound | Two independent destination operators fail from one host with valid local collector health | Separate path evidence confirms scope on that host | F | Successful path narrows scope. Exclude host exhaustion and gateway faults before attributing transit |
| B Domestic | Two independent domestic operators fail with a healthy international control from the same host | Second observer on another AS agrees | F | Mixed domestic results imply partial reachability. Unknown target location invalidates cohort. Consider common transit |
| C International | Two independent international operators fail with a healthy domestic control | Independent observer and path agree | F | A reachable subset limits scope. Shared DNS failure invalidates broad attribution. Consider provider outage |
| D Remote service | Repeated expected application exchanges fail at one service while a comparable control succeeds | Independent observer agrees for that service | F | Valid response contradicts total failure. ICMP alone is invalid. Check maintenance and authentication |
| E External inbound | Two independent external observers fail toward one approved service with healthy observer controls | Third external vantage on separate transit agrees | F | External success narrows paths. No external vantage means unknown. Check listener, NAT and firewall |
| F Address-specific | Independent observers agree on address-scoped degradation with healthy comparable services and prior reachability | Independent operational evidence corroborates symptom only | F+B | Address reassignment invalidates comparison. Account for routing or service changes. Agent loss alone is invalid |
| G Protocol-specific | Repeated divergence of comparable documented protocol outcomes with working controls | Independent observer reproduces divergence | F+B | Configuration changes invalidate comparison. UDP silence alone is invalid. Check DNS variation, TLS/SNI configuration and protocol support |
| H Historical degradation | Sustained breach of a configured baseline deviation with stable local load and control series | Independent measurement series corroborates decline | F+B | Changed workload invalidates comparison. Check congestion, measurement limits and capacity before suspecting throttling |
| I Regional | Observers on two regional ASes agree across independent targets while external controls work | Independent regional dataset corroborates timing and scope | F+B | Unaffected areas narrow region. Shared infrastructure invalidates independence. Consider route changes and observer bias |
| J Missing or stale | No live reachability conclusion. Record missing after missed deadline and stale on freshness expiry | No promotion by elapsed time | No B needed | Fresh valid observations resume current assessment only. Check scheduler, clock, agent link and storage |

An Iranian standalone host can assess outbound domestic and international cohorts. Its own outbound measurements cannot establish external inbound status. One domestic success never establishes nationwide health. One international failure never establishes a nationwide outage. A disconnected agent proves neither blocking nor censorship. Never equate failed ICMP with application failure or UDP silence with port blocking. When both cohorts fail evaluate A before any regional hypothesis.
