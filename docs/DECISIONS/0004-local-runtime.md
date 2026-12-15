# 0004 · Local process and task ownership

Phase 1 local decision, pending independent review. ADR 0002 describes the graph at Phase 0. Only inm-server and inm-core are packages now. Keep deployment and observation values in core. Put all executable behavior in the server composition root until another consumer needs it.

Use a single-thread Tokio executor with one scheduler-owned JoinSet. The small fixed registration ceiling makes scanning deadlines inexpensive and bounds memory without a second queue. Static function pointers restrict jobs to reviewed code. No job may detach child tasks or perform blocking work. A task deadline is cooperative. Future blocking collectors need separate bounded execution and cancellation review before admission.

During development a socket-based signal wakeup failed in a sandbox denying socket sends. Use signal-hook atomic registration with a sleeping 200 ms timer instead. This adds up to five idle checks per second and shutdown detection latency while removing the socket dependency. Both real process signal tests must pass in the restricted environment. The drain timeout starts when the flag is observed.

[ADR 0005](0005-runtime-bounds.md) isolates stderr in one process-owned worker. The Tokio executor remains single-threaded. Check the atomic stop flag before each admission as well as on timer wakes. A signal can arrive between the final check and spawn. Drain outstanding futures on recognition.

Every future collector must specify bounds for allocation, execution and synchronous work per poll. Require cooperative cancellation and no detached tasks. Keep blocking operations off the scheduler thread. Before admitting native work, document its isolated execution context, bounded worker count and queue, interruption mechanism and termination behavior when a call cannot return. Dropping a Tokio future cannot forcibly stop native code.
