# Release policy

Phase 0 produces no distribution. For future semantic versions require reviewed changes, passing CI, dependency and security review, performance evidence, migration notes and recovery instructions. Validate Ubuntu 22.04 and 24.04 and Debian 12 and 13 on AMD64 and ARM64 before claiming support.

Build from a reviewed tag with locked dependencies. Publish source matching each binary, license, component inventory, provenance and a signed manifest binding version, architecture and artifact digest. Provide corresponding source access to network users of modified deployments under the AGPL.

Online, mirror and offline installs share a pinned verification key and signature, freshness, target and checksum checks before execution. Reject unauthorized downgrades. Stage beside the current version, back up configuration and consistent database state, verify restoration, validate migrations and switch atomically. On failed health check restore the matching binary and data snapshot before reopening writes. Require explicit approval for destructive recovery. Never deploy from routine CI.
