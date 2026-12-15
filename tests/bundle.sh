#!/usr/bin/env bash
# Run only against an archive built in this job or authenticated independently.
set -euo pipefail
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
export HOME="$tmp/home"
mkdir "$HOME"
archive=$(realpath "$1")
rev=$(git rev-parse HEAD)
(cd "$(dirname "$archive")" && sha256sum -c "$(basename "$archive").sha256")
tar xzf "$archive" -C "$tmp"
cd "$tmp/bundle"
cli=$HOME/.local/bin/inm-monitor
root=$HOME/.local/share/inm-monitor
for mode in standalone central agent; do
    bash setup.sh "$rev" "$mode" </dev/null
    "$cli" doctor
    echo '# keep' >> "$root/config.toml"
    bash setup.sh "$rev" "$mode" </dev/null
    grep -q keep "$root/config.toml"
    if [[ $mode == standalone ]]; then
        "$cli" dashboard info
        "$cli" dashboard backup
        test -s "$root/monitor.backup"
        (cd "$root" && "$cli" alerts check > /dev/null)
    fi
    "$root/current/uninstall.sh" --purge DELETE
    [[ ! -L $cli ]]
done
echo changed >>web/app.js
if bash setup.sh "$rev" standalone </dev/null; then exit 1; fi
echo 'Three installation modes and integrity refusal passed'
