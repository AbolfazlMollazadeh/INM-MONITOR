# Experimental installation · [فارسی](INSTALL.fa.md)

Use an unprivileged dedicated account on Linux. Debian 13 AMD64 was tested locally. Ubuntu 22.04/24.04, Debian 12 and ARM64 are intended targets awaiting verification. Have Bash, Git, rustup with Rust 1.85.0 or compatible stable, a linker and C compiler, pkg-config, libssl-dev, CA certificates, tar, coreutils and util-linux installed. The menu editor uses vi. No packages, firewall changes, VPN settings, startup services or root permissions are applied. The production installer remains planned for Phase 12.

## Install from a trusted revision

Obtain the exact 40-character REV independently from the reviewed publication report. Never substitute the latest branch tip automatically. Set ROLE to standalone (default), central or agent. Use one role per Linux account. There is no signed binary distribution. Build the locked Git tree. Trust the local Git, Cargo, TLS roots, package registry and build toolchain. The local SHA-256 manifest detects accidental corruption only.

```bash
export ROLE=standalone
read -rp 'Trusted revision: ' REV
( set -eu; [[ $REV =~ ^[0-9a-f]{40}$ ]]; d=$(mktemp -d); git clone --no-checkout --single-branch -b integration/phases-8-16 https://github.com/AbolfazlMollazadeh/INM-MONITOR.git "$d"; git -C "$d" checkout --detach "$REV"; bash "$d/install.sh" --revision "$REV" --mode "$ROLE" --lang en )
```

Manual alternative in the verified checkout: run `cargo +1.85.0 build --release --workspace --locked` and use target/release/inm-monitor and target/release/inm-agent directly. For interactive installation use `bash install.sh --revision "$REV"`. Repeating installation validates the cached version. The checkout can be removed after inspection.

```bash
export PATH="$HOME/.local/bin:$PATH"
cd "$HOME/.local/share/inm-monitor"
inm-monitor
inm-monitor doctor
inm-monitor snapshot
inm-monitor capacity
inm-monitor config validate --config config.toml
inm-monitor run --config config.toml
```

Ctrl+C stops the foreground process. The default engine measures process uptime. Use snapshot for host data. Configure explicit [outbound targets and evidence](LOCAL_CHECKS.md) and [read-only panel exports](PANEL_COMPATIBILITY.md) independently. Panel access needs neither a node nor a listener. Never save tokens in TOML. For central and agent roles see [enrollment](AGENT.md) and [deployment](DISTRIBUTED_MONITORING.md).

## Menu and maintenance

Only an interactive terminal with no arguments opens the menu. NO_COLOR disables ANSI. Options 01–04 use an optional transient systemd user unit. They do not control foreground runs. No automatic startup on boot. Check 11 for the last 40 journal lines or use foreground stderr. Option 05 starts foreground configured checks. Use 12 to edit role settings, 14 to switch language and 00 to exit.

Stop running processes before switching versions. Keep a private backup of the directory, especially keys and sequence state. Avoid restoring old replay counters. For remote updates supply a separately verified full SHA. Build, checksum and config/doctor failures before activation leave the old current link intact. Rollback swaps executables only. Verify distributed configuration and certificate validity separately. Older builds remain on disk until uninstall.

```bash
cd "$HOME/.local/share/inm-monitor"
current/install.sh --update "$NEW_TRUSTED_REV"
current/install.sh --rollback
current/uninstall.sh
```

Default uninstall preserves settings and credentials. Instead use `current/uninstall.sh --purge DELETE` only to also remove config.toml, mode and language. Node records, keys, spool and additional settings remain for controlled manual disposal. Revoke credentials first. No remote deletion. Missing user services, failed builds or invalid configs require local troubleshooting. Verify prerequisites, working directory permissions (0700), clock synchronization and the selected role. Do not disable TLS checks.

## Private web trial

Standalone and central installs also require Python 3.10+ with sqlite3 and ssl, plus the OpenSSL command. The source installer copies the frontend and service, validates a local certificate, initializes SQLite and preserves existing settings. Stop the foreground dashboard or its transient user unit before installing again. No persistent service is enabled.

```bash
export PATH="$HOME/.local/bin:$PATH"
inm-monitor dashboard admin
inm-monitor dashboard serve
```

From your workstation run `ssh -N -L 127.0.0.1:8443:127.0.0.1:8443 USER@VPS` and open https://127.0.0.1:8443 after verifying the certificate fingerprint against installer output. Change dashboard.port and use the same local and remote port if occupied. Use Ctrl+C for a foreground stop. Alternatively use `inm-monitor dashboard start` and `inm-monitor dashboard stop` with a systemd user session. Create a read-only login with `inm-monitor dashboard viewer` while stopped. No built-in password.

Use `inm-monitor dashboard backup` for a local SQLite copy. Stop first for `inm-monitor dashboard restore` and confirm replacement of accounts and history. Back up configuration, incident and queue files separately. Never restore stale agent sequence state. Menu options 16–22 cover web instructions, external checks, alert rules, Telegram queue, database backup, restore and rollback. See [dashboard limitations](DASHBOARD.md).
