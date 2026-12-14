# Phase 0 remediation record

Audited parent `d631688c5d040d24ac7f6666a4801732a570490a`. Original baseline `c017a354a9702adee8db77b3064dbc85dc2c8e5f`. Blocking reflects the independent audit. RESOLVED concerns the Phase 0 deliverable only. Runtime scenarios in [the test strategy](TEST_STRATEGY.md) remain future acceptance work.

Paths below are relative to docs unless prefixed with ../. ADR 2 and ADR 3 refer to [dependency boundaries](DECISIONS/0002-dependency-boundaries.md) and [credential lifecycle](DECISIONS/0003-credential-lifecycle.md).

| Finding | Severity | Blocking | Affected files | Correction and review evidence | Remaining limitation | Status |
|---|---|---|---|---|---|---|
| AUD-001 | P2 | Yes | ../ARCHITECTURE.md, ADR 2, TEST_STRATEGY.md | Explicit imports and sole outbound executor. Topological sort of 13 components succeeds, security imports core only | Future import and runtime enforcement | RESOLVED |
| AUD-002 | P2 | Yes | ../ARCHITECTURE.md, TEST_STRATEGY.md | Eleven metrics distinguish state projections, per-family kernel accounting and vendor scopes. Reviewed missing family and reset cases | Parser fixtures pending | RESOLVED |
| AUD-003 | P3 | No | ../Cargo.toml, ../crates/inm-core/Cargo.toml, ../README.md, DEPENDENCY_POLICY.md, ../.github/workflows/ci.yml | Inherited 1.85.0 confirmed by metadata and exact locked test and build | Recheck after updates | RESOLVED |
| AUD-004 | P2 | Yes | NETWORK_DIAGNOSTICS.md, TEST_STRATEGY.md | A–J table separates target diversity from observer independence. Local-only E and stale J cannot promote | No calibrated probabilities or live rules | RESOLVED |
| AUD-005 | INFO | No | PANEL_COMPATIBILITY.md | Matrix unchanged with 13 targets, nine planned and four under investigation | Canonical projects, contracts and version tests pending | DEFERRED VERIFICATION |
| AUD-006 | P2 | Yes | THREAT_MODEL.md, RELEASE_POLICY.md, ADR 3, TEST_STRATEGY.md | Traced interrupted activation, mixed key reads and lost historical versions to explicit recovery outcomes | No cryptography or restore drill | RESOLVED |
| AUD-007 | P3 | No | THREAT_MODEL.md, PERFORMANCE_BUDGET.md, TEST_STRATEGY.md | Seven operation budgets combine client and global caps, deadlines and rejection semantics | Unbenchmarked | RESOLVED |
| AUD-008 | P3 | No | ALERT_POLICY.md, THREAT_MODEL.md, TEST_STRATEGY.md | Reviewed allowlists for private, public and disabled destinations including revoked retries | No transport tests | RESOLVED |
| AUD-009 | P2 | Yes | ALERT_POLICY.md, ../ARCHITECTURE.md, TEST_STRATEGY.md | Traced critical transitions from queue saturation to DB loss, volatile limits, restart and reconciliation | Fault injection pending | RESOLVED |
| AUD-010 | P3 | No | TOXIC_MODE.md, ALERT_POLICY.md, TEST_STRATEGY.md | Original catalog byte prefix preserved. Nonzero recovery falls back to general recovery and incomplete weeks cannot earn praise | Renderer pending | RESOLVED |
| AUD-011 | P3 | No | PERFORMANCE_BUDGET.md, TEST_STRATEGY.md | Distinguished sampled, lifetime, virtual and cgroup observations with spike and soak scenarios | No executable measurements | RESOLVED |
| AUD-012 | P2 | No | ../.github/workflows/ci.yml, ../README.md, DEPENDENCY_POLICY.md, RELEASE_POLICY.md | Official [checkout v6.0.2 commit](https://github.com/actions/checkout/commit/de0fac2e4500dabe0009e67214ff5f5447ce83dd) matches both pins. Locked commands and credential settings checked | Hosted runner and stable channel move | RESOLVED |
| AUD-013 | INFO | No | ../.github/workflows/ci.yml, RELEASE_POLICY.md | Local checks distinguished from release evidence | Remote CI requires separate publication authorization | DEFERRED VERIFICATION |
| AUD-014 | INFO | No | TEST_STRATEGY.md, RELEASE_POLICY.md | Explicit two-architecture by four-OS matrix | All eight platform cells pending | DEFERRED VERIFICATION |

## Local evidence

On x86_64-unknown-linux-gnu, rustc and Cargo 1.100.1 passed locked metadata, formatting, locked Clippy with warnings denied, locked tests and locked build. Rust 1.85.0 passed locked tests and build. Each test invocation ran one standalone-default assertion with zero failures, ignores or doctests. Each command exited 0. No external Rust dependencies, license edits, lockfile changes or Rust source changes. The compiler checks cover the library alone. No remote workflow or deployment was requested.
