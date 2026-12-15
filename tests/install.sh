#!/usr/bin/env bash
# Run from a full checkout with dependencies cached. No external service needed.
set -euo pipefail
export HOME=$(mktemp -d)
trap 'rm -rf -- "$HOME"' EXIT
export NO_COLOR=1 CARGO_NET_OFFLINE=true
dir=$HOME/.local/share/inm-monitor
cli=$HOME/.local/bin/inm-monitor
rev=$(git rev-parse HEAD)
for role in standalone central agent; do
    ./install.sh --revision "$rev" --mode "$role" --lang en
    echo '# preserved' >>"$dir/config.toml"
    ./install.sh --revision "$rev"
    grep -q preserved "$dir/config.toml"
    "$cli" doctor
    if [[ $role == standalone ]]; then
        "$cli" dashboard info
        "$cli" dashboard backup
        test -s "$dir/monitor.backup"
        printf '06\n09\n14\n00\n' | timeout 10 script -qec "$cli" /dev/null >"$HOME/session"
        grep -q local_snapshot "$HOME/session"
        grep -q capacity= "$HOME/session"
        grep -q 'شروع پایش' "$HOME/session"
        [[ $(cat "$dir/language") == fa ]]
        "$dir/current/uninstall.sh"
        grep -q preserved "$dir/config.toml"
        ./install.sh --revision "$rev"
    fi
    touch "$dir/unrelated"
    "$dir/current/uninstall.sh" --purge DELETE
    [[ -e $dir/unrelated && ! -L $cli && ! -e $dir/config.toml ]]
done
