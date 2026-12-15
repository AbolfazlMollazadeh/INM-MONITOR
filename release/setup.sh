#!/usr/bin/env bash
# Use only after verifying the enclosing artifact and full revision.
set -euo pipefail
umask 077
cd "$(dirname "$(realpath "$0")")"
[[ $EUID -ne 0 && $# -ge 1 && $1 =~ ^[0-9a-f]{40}$ && $(cat REVISION) == "$1" && $(cat ARCH) == "$(uname -m)" ]] || exit 2
role=${2:-standalone}
case "$role" in standalone|central|agent) ;; *) exit 2;; esac
for cmd in sha256sum flock realpath; do command -v "$cmd" >/dev/null || exit 1; done
sha256sum --quiet -c SHA256SUMS
if ! (command -v openssl && command -v python3 && python3 -I -c 'import ssl,sqlite3,sys;sys.exit(sys.version_info<(3,10))' && /sbin/ldconfig -p | grep 'libssl.so.3') >/dev/null; then
    [[ -t 0 ]] || exit 1
    read -rp 'Install OS dependencies using apt? Type INSTALL: ' answer
    [[ $answer == INSTALL ]] || exit 1
    sudo apt-get update
    sudo apt-get install ca-certificates openssl python3 util-linux coreutils
fi
bash install.sh --verified-bundle "$1" --mode "$role" --lang "${3:-en}"
if [[ $role != agent && -t 0 ]]; then
    cli=$HOME/.local/bin/inm-monitor
    if ! python3 -I -c 'import sqlite3,os,sys; sys.exit(not sqlite3.connect(os.path.expanduser("~/.local/share/inm-monitor/monitor.sqlite")).execute("select 1 from users where role=?",("admin",)).fetchone())'; then
        "$cli" dashboard admin
    fi
    read -rp 'Start foreground dashboard now? [y/N] ' start
    if [[ $start == y ]]; then exec "$cli" dashboard serve; fi
fi
