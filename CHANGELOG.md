# Experimental development series

## 0.1.0 preview

Standalone Rust collector, optional mTLS agent and central receiver, constrained external checks, aggregate panel readers, private webhook and Telegram notification commands, bilingual loopback dashboard, SQLite history, local sponsorship and public projections. See docs/PHASE_15.md for evidence and outstanding acceptance gates. No production guarantee.

Upgrade only from a reviewed Git revision or provenance-verified bundle. Stop services, record the old revision and run inm-monitor dashboard backup. Back up private configuration separately. Preserve agent and receiver replay state. Reinstall under the same account and mode. Use current/install.sh --rollback for a prior cached binary and inm-monitor dashboard restore for a known compatible database while stopped. Never downgrade across incompatible schema versions.
