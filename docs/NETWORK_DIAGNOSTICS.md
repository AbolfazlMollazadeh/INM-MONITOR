# Measurement and diagnosis plan

Schedule only explicitly authorized service targets with configurable intervals, global and per-target concurrency limits, bounded queues, end-to-end deadlines and cancellation on shutdown or policy change. Skip overlapping runs and expose gaps. Active upload/download tests default off and require byte, rate and frequency limits.

Plan IPv4 and IPv6 observations for ICMP loss, latency and jitter, TCP, application-acknowledged UDP, DNS, HTTP(S), certificate expiry and verified TLS handshakes. UDP silence is ambiguous. Correlate MTU, traceroute and MTR observations with interface errors/drops, throughput, ASN and independent BGP data. Intermediate hop loss alone cannot establish endpoint loss.

## Evidence contract

Store raw outcomes separately from derived diagnoses. Include observation IDs, source, UTC timestamps, direction, protocol, region, baseline window, coverage, confidence, alternatives and rule revision. Compare like-for-like by vantage, target, time of day and address family. Exclude outages and gaps from healthy baselines and require minimum coverage before trend claims.

Start with low confidence for isolated observations. Require repeated failures across at least two independent target operators and healthy controls for a moderate scope hypothesis. Require corroboration from another independent vantage or external dataset for high confidence in scope. Intent remains unknown.

| Pattern | Candidate interpretation | Check alternatives |
|---|---|---|
| Domestic or international cohort fails while the other succeeds | Scoped outbound disruption | Transit failure, shared provider |
| Both fail locally | Local connectivity failure | Host pressure, gateway outage |
| External observations fail toward an approved local service | Possible inbound disruption | Service health, NAT or firewall |
| Independent observers report address or service-specific failures | Suspected IP or port restriction | Maintenance, routing or listener changes |
| DNS answers, TLS/SNI outcomes or protocol success diverge | DNS, handshake or protocol anomaly, possible filtering or DPI | CDN geography, certificate rotation, configuration |
| Sustained throughput decline against baseline | Suspected throttling | Congestion, capacity, measurement limits |
| Multiple sites in one region degrade with route changes | Regional outage or routing anomaly | Observer bias, normal path changes |

No inbound inference from local-only data. A disconnected agent proves neither blocking nor censorship. A single failure never confirms either.
