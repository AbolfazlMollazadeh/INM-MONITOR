#!/usr/bin/env bash
set -euo pipefail
root=$HOME/.local/share/inm-monitor
[[ $EUID != 0 && ! -L $root && -f $root/.managed-v1 ]] || exit 1
cd "$root"
exec 9>install.lock
flock -n 9 || exit 1
[[ $# == 0 || ( $# == 2 && $1 == --purge && $2 == DELETE ) ]] || exit 2
if systemctl --user is-active --quiet inm-monitor-trial.service inm-dashboard.service 2>/dev/null; then
    echo 'Stop the trial unit first / ابتدا سرویس آزمایشی را متوقف کنید' >&2
    exit 1
fi
for exe in inm-monitor inm-agent; do
    path=$HOME/.local/bin/$exe
    if [[ $(readlink "$path" || true) == "$root/current/$exe" ]]; then unlink "$path"; fi
done
for dir in versions/*; do
    [[ $dir =~ ^versions/[0-9a-f]{40}$ && ! -L $dir && -f $dir/SHA256SUMS ]] || continue
    for name in engine inm-monitor inm-agent inm-dashboard.service install.sh uninstall.sh default.toml dashboard.py app.js style.css index.html alerts.toml SHA256SUMS; do
        rm -f -- "$dir/$name"
    done
    rmdir "$dir" || printf 'Preserved extra files in %s\n' "$dir"
done
rm -f current previous
if [[ $# == 2 ]]; then
    rm -f config.toml language mode
    printf 'Private node state retained for manual review / داده‌های خصوصی گره حفظ شد\n'
else
    printf 'Settings preserved / تنظیمات حفظ شد\n'
fi
