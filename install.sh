#!/usr/bin/env bash
# Experimental user installation from an authenticated Git checkout.
set -euo pipefail
umask 077
die(){ printf '%s\n' "$*" >&2; exit 1; }
(( EUID != 0 )) || die "Run as an unprivileged user / با کاربر عادی اجرا کنید"
[[ $HOME == /* && $HOME != / ]] || die 'Invalid HOME'
checkout=$(dirname "$(realpath "${BASH_SOURCE[0]}")")
root=$HOME/.local/share/inm-monitor
bin=$HOME/.local/bin
repo=https://github.com/AbolfazlMollazadeh/INM-MONITOR.git
mode= lang= action=install rev=
while (($#)); do
    case $1 in
        --mode) mode=${2:?}; shift;;
        --lang) lang=${2:?}; shift;;
        --verified-bundle) action=bundle; rev=${2:?}; shift;;
        --revision) rev=${2:?}; shift;;
        --update) action=update; rev=${2:?}; shift;;
        --rollback) action=rollback;;
        *) die 'Usage: install.sh --revision SHA [--mode standalone|central|agent] [--lang en|fa] | --update SHA | --rollback';;
    esac
    shift
done
. /etc/os-release
case "$ID:$VERSION_ID" in ubuntu:22.04|ubuntu:24.04|debian:12|debian:13) ;; *) die "Unsupported OS $ID $VERSION_ID";; esac
case $(uname -m) in x86_64|aarch64) ;; *) die 'Unsupported architecture';; esac
[[ ! -L $root && ( ! -e $root || -f $root/.managed-v1 ) ]] || die "Unmanaged installation path"
mkdir -p "$bin" "$root"
chmod 700 "$root"
touch "$root/.managed-v1"
exec 9>"$root/install.lock"
flock -n 9 || die 'Another installation is active'
cd "$root"
mkdir -p versions
if [[ -f mode ]]; then
    [[ -z $mode || $mode == "$(cat mode)" ]] || die 'Existing role differs'
    mode=$(cat mode)
    lang=$(cat language)
fi
if [[ -t 0 && -z $lang ]]; then read -rp 'English / فارسی [en/fa] ' lang; fi
lang=${lang:-en}
case $lang in en|fa) ;; *) die 'Expected en or fa';; esac
if [[ -t 0 && -z $mode ]]; then
    read -rp '1 Standalone / محلی  2 Central / مرکزی  3 Agent / عامل [1] ' mode
fi
case $mode in ''|1|standalone) mode=standalone;; 2|central) mode=central;; 3|agent) mode=agent;; *) die 'Invalid role';; esac
if [[ $mode != agent ]]; then
    for tool in openssl python3; do command -v "$tool" >/dev/null || die "Missing $tool"; done
    python3 -I -c 'import sqlite3, ssl, sys; sys.exit(sys.version_info < (3,10))' || die 'Python 3.10+ with SQLite and TLS required'
fi
old=$(readlink current || true)
for exe in inm-monitor inm-agent; do
    dest=$bin/$exe
    if [[ -e $dest || -L $dest ]]; then
        [[ $(readlink "$dest") == "$root/current/$exe" ]] || die "Unmanaged $dest"
    fi
done
tmp=$(mktemp -d "$root/.stage.XXXXXXXX")
trap 'rm -rf -- "$tmp"' EXIT
if [[ $action == rollback ]]; then
    rev=$(cat previous)
fi
[[ $rev =~ ^[0-9a-f]{40}$ ]] || die 'Supply an independently verified full Git commit SHA'
dir=versions/$rev
if [[ ! -d $dir ]]; then
    [[ $action != rollback ]] || die 'Previous build unavailable'
    if [[ $action == bundle ]]; then
        [[ $(cat "$checkout/REVISION") == "$rev" && $(cat "$checkout/ARCH") == "$(uname -m)" ]] || die 'Wrong bundle'
        (cd "$checkout" && sha256sum --quiet -c SHA256SUMS)
        mkdir "$tmp/build"
        (
            cd "$checkout"
            install -m700 inm-monitor "$tmp/build/engine"
            install -m700 inm-agent install.sh uninstall.sh "$tmp/build/"
            install -m700 menu.sh "$tmp/build/inm-monitor"
            install -m600 web/{dashboard.py,index.html,app.js,style.css} configs/alerts.toml inm-dashboard.service "$tmp/build/"
            install -m600 configs/inm-monitor.toml "$tmp/build/default.toml"
            cd "$tmp/build"
            sha256sum ./* > SHA256SUMS
        )
    else
    for tool in git cargo rustc cc pkg-config tar sha256sum; do
        command -v "$tool" >/dev/null || die "Missing $tool / نیاز به $tool"
    done
    pkg-config --exists openssl || die 'Install libssl-dev'
    if [[ $action == update ]]; then
        git init -q "$tmp/git"
        git -C "$tmp/git" fetch --no-tags --depth=1 "$repo" "$rev"
        src=$tmp/git
    else
        src=$checkout
    fi
    export GIT_NO_REPLACE_OBJECTS=1
    [[ $(git -C "$src" rev-parse "$rev^{commit}") == "$rev" ]] || die 'Revision unavailable'
    git -C "$src" fsck --strict --no-dangling "$rev"
    mkdir "$tmp/source" "$tmp/build"
    git -C "$src" archive "$rev" | tar -xf - -C "$tmp/source"
    (
        cd "$tmp/source"
        cargo build --workspace --locked --release --jobs 2 --target-dir target
        install -m700 target/release/inm-monitor "$tmp/build/engine"
        install -m700 target/release/inm-agent "$tmp/build/"
        install -m700 install.sh uninstall.sh "$tmp/build/"
        install -m700 menu.sh "$tmp/build/inm-monitor"
        cp configs/inm-monitor.toml "$tmp/build/default.toml"
        if [[ -f release/inm-dashboard.service ]]; then install -m600 release/inm-dashboard.service "$tmp/build/"; fi
        if [[ -f web/dashboard.py ]]; then
            install -m600 web/{dashboard.py,index.html,app.js,style.css} configs/alerts.toml "$tmp/build/"
        fi
        cd "$tmp/build"
        sha256sum ./* > SHA256SUMS
    )
    fi
    mv -T "$tmp/build" "$dir"
fi
(cd "$dir" && sha256sum -c SHA256SUMS)
[[ $mode == standalone || -x $dir/inm-agent ]] || die 'Distributed role unavailable'
if [[ $mode == agent && ! -e agent.toml ]]; then
    cat >agent.toml <<'AGENT'
# Fill node and ip before running. No automatic remote destination.
node = ""
ip = ""
port = 9443
allow_private = false
max_batches = 32
max_bytes = 2097152
retention_secs = 3600
AGENT
fi
[[ -f config.toml ]] || install -m600 "$dir/default.toml" config.toml
"$dir/engine" config validate --config config.toml
"$dir/engine" doctor
if [[ -n $old && $old != "$dir" ]]; then
    printf '%s\n' "${old##*/}" > "$tmp/previous"
    mv -T "$tmp/previous" previous
fi
if [[ $mode != agent && -f $dir/dashboard.py ]]; then
    [[ -f alerts.toml ]] || install -m600 "$dir/alerts.toml" alerts.toml
    [[ -f dashboard.port ]] || echo 8443 > dashboard.port
    if [[ ! -e dashboard.crt && ! -e dashboard.key ]]; then
        openssl req -newkey ec -pkeyopt ec_paramgen_curve:prime256v1 -nodes -x509 -days 365 \
          -keyout "$tmp/dashboard.key" -out "$tmp/dashboard.crt" -subj /CN=localhost -addext subjectAltName=IP:127.0.0.1
        install -m600 "$tmp/dashboard.key" dashboard.key
        install -m600 "$tmp/dashboard.crt" dashboard.crt
    fi
    python3 -I "$dir/dashboard.py" init
fi
printf '%s\n' "$mode" > mode
printf '%s\n' "$lang" > language
ln -s "$dir" "$tmp/current"
mv -Tf "$tmp/current" current
for exe in inm-monitor inm-agent; do
    if [[ -x current/$exe && ! -L $bin/$exe ]]; then ln -s "$root/current/$exe" "$bin/$exe"; fi
done
printf 'INM-MONITOR %s %s\n%s/inm-monitor\n' "$mode" "$rev" "$bin"

if [[ $mode != agent && -f current/dashboard.py ]]; then
    printf 'Dashboard · داشبورد https://127.0.0.1:%s\n' "$(cat dashboard.port)"
    openssl x509 -in dashboard.crt -noout -fingerprint -sha256
    printf '%s\n' 'First administrator / مدیر اولیه: inm-monitor dashboard admin' 'Start / اجرا: inm-monitor dashboard serve' 'https://github.com/AbolfazlMollazadeh/INM-MONITOR/blob/integration/phases-8-16/docs/DASHBOARD.md'
    if systemctl --user is-active --quiet inm-dashboard.service 2>/dev/null; then echo 'User dashboard unit active'; else echo 'User dashboard unit inactive or unavailable'; fi
fi
