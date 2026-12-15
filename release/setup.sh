#!/usr/bin/env bash
# Use only after verifying the enclosing artifact and full revision.
set -euo pipefail
umask 077
cd "$(dirname "$(realpath "$0")")"
[[ $# -ge 1 && $1 =~ ^[0-9a-f]{40}$ && $(cat REVISION) == "$1" && $(cat ARCH) == "$(uname -m)" ]] || exit 2
role=${2:-standalone}
case "$role" in standalone|central|agent) ;; *) exit 2;; esac
for cmd in sha256sum flock realpath; do command -v "$cmd" >/dev/null || exit 1; done
sha256sum --quiet -c SHA256SUMS
if ! (command -v openssl && command -v python3 && python3 -I -c 'import ssl,sqlite3,sys;sys.exit(sys.version_info<(3,10))' && /sbin/ldconfig -p | grep 'libssl.so.3') >/dev/null; then
    [[ -t 0 ]] || exit 1
    read -rp 'Install OS dependencies using apt? Type INSTALL: ' answer
    [[ $answer == INSTALL ]] || exit 1
    elevate=()
    if (( EUID )); then elevate=(sudo); fi
    "${elevate[@]}" apt-get update
    "${elevate[@]}" apt-get install ca-certificates openssl python3 util-linux coreutils
fi
if (( EUID == 0 )); then
    # Never run the installer or application against a root-owned HOME.
    account=inm-monitor
    home=/var/lib/inm-monitor
    marker=/var/lib/inm-monitor-rc.uid
    if ! id "$account" >/dev/null 2>&1; then
        [[ ! -e $marker && ! -L $marker && ! -e $home && ! -L $home ]] || exit 1
        useradd --system --user-group --home-dir "$home" --create-home --shell /usr/sbin/nologin "$account"
        id -u "$account" > "$marker"
    fi
    uid=$(id -u "$account")
    [[ $uid != 0 && -f $marker && ! -L $marker && $(stat -c %u "$marker") == 0 &&
       $(cat "$marker") == "$uid" && ! -L $home && $(stat -c %u "$home") == "$uid" &&
       $(getent passwd "$account" | cut -d: -f6-7) == "$home:/usr/sbin/nologin" ]] ||
        { echo 'Refusing unmanaged runtime account or directory' >&2; exit 1; }
    chmod 700 "$home"
    stage=$(mktemp -d /var/tmp/inm.XXXXXXXX)
    trap 'rm -rf -- "$stage"' EXIT
    cp -R . "$stage/"
    chown -R "$account:$account" "$stage"
    echo "Management: runuser -u $account -- $home/.local/bin/inm-monitor"
    cd /
    runuser -u "$account" -- env -i HOME="$home" PATH=/usr/bin:/bin TERM="${TERM:-dumb}" bash "$stage/setup.sh" "$@"
    exit 0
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
