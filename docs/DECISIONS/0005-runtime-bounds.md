# 0005 · Logging isolation and fair scheduling

Phase 1 local decision, pending independent regression review. This extends [ADR 0004](0004-local-runtime.md).

## Output

A synchronous stderr write stalled signal polling and cancellation. Changing O_NONBLOCK on an inherited descriptor can affect other users of the same open file description. Reopening procfs descriptors is unreliable for sockets and redirected files. Nonblocking flags alone also cannot isolate regular file stalls. Keep the existing structured formatter and use a single standard-library writer thread with a private duplicate of stderr. No other thread uses that file handle. The worker does not hold a standard stream lock while writing.

Only bounded, reviewed fields may enter tracing. The formatter hands each complete record to a nonblocking channel submission. Limit the payload to 1,024 bytes per record and 32 queued records (32 KiB). Allow one record in the writer and one transient submission in addition to the queue. These are payload bounds, excluding allocation metadata, thread stack and temporary formatting. Drop the incoming record on overflow, oversize or receiver loss. A full single write counts as delivered to the descriptor. Short writes, interruptions, broken pipes and unavailable descriptors count as failures. A later record gets a new attempt. There is no retry, recursive diagnostic or durability guarantee.

The process owns the worker. After closing senders, allow up to 50 ms for natural completion and join only a finished worker. On expiry the executable returns immediately and Linux terminates the remaining thread at process exit. Never use this pattern for an independently restartable in-process component. Outstanding records can be lost. This deliberate tradeoff adds one thread and one file descriptor while keeping the scheduler independent of sink progress.

## Scheduling

Skipping every capacity conflict starved a staggered task. One pending timestamp per task retains demand without creating a catch-up queue. Round-robin scans resume after the last admitted index on every due wake and completion. For N tasks, once continuously eligible, a pending task can be passed by at most N−1 other admissions. The bound assumes the executor makes progress, tasks yield, completions are collected and slots keep opening. If an opportunity occurs at least every D seconds, admission takes at most N × D plus scheduling overhead. Waiting for the same task's previous invocation to complete precedes eligibility.

An executor may resume with the timer and inner future both ready. The wrapper checks monotonic time again on completion. The deadline is exclusive. A timely result waiting in the join set keeps its completion timestamp. See the [engine contract](../CORE_ENGINE.md) for precise accounting.

## Unwinding and loss accounting

Install an atomic-only process panic hook before creating the writer or runtime. Never chain the synchronous default hook or inspect payloads. This trades default panic diagnostics for availability and privacy. The process counter includes all panics, including those outside jobs. Only reviewed unwind-safe jobs with nonblocking, nonpanicking destructors and ordinary panic payloads are admissible. Isolate construction and polling and apply the same exclusive completion cutoff to unwinds as to returned errors. Abort, double panic and native stalls remain outside recovery.

A record owns one outstanding reservation. Finalization assigns exactly one outcome, including failure for an abandoned queued or in-flight record when the worker unwinds. The worker guard latches unexpected loss. Future submissions to a disconnected worker are dropped. There is no respawn or fallback write. Forced process exit after the sink grace can still lose outstanding work without a final snapshot.
