#!/usr/bin/env bash
set -eu
umask 077
root=$HOME/.local/share/inm-monitor
engine=$root/current/engine
if [[ ${1:-} == dashboard ]]; then
    cd "$root"
    shift
    [[ $(cat mode) != agent && $# == 1 ]] || exit 2
    case $1 in
        start) exec systemd-run --user --collect --unit=inm-dashboard.service --working-directory="$root" -p NoNewPrivileges=yes -p UMask=0077 /usr/bin/python3 -I "$root/current/dashboard.py" serve;;
        stop) [[ $(systemctl --user show -p WorkingDirectory --value inm-dashboard.service) == "$root" ]] && exec systemctl --user stop inm-dashboard.service; exit 1;;
        admin|viewer|serve|backup|restore|info) exec python3 -I "$root/current/dashboard.py" "$1";;
        *) exit 2;;
    esac
fi
if (($#)) || [[ ! -t 0 || ! -t 1 ]]; then exec "$engine" "$@"; fi
cd "$root"
unit=inm-monitor-trial.service
en=('Start monitoring' 'Stop monitoring' 'Restart monitoring' 'Monitoring status' 'Network diagnostics' 'Server resources' 'Restriction intelligence' 'VPN panel configuration' 'Capacity analysis' 'Monitoring nodes' 'View logs' 'Configuration' 'Update INM-MONITOR' 'Change language' 'Uninstall INM-MONITOR' 'Dashboard' 'External checks' 'Alert rules' 'Telegram status' 'Database backup' 'Restore database' 'Rollback' 'Exit')
fa=('شروع پایش' 'توقف پایش' 'راه‌اندازی دوباره پایش' 'وضعیت پایش' 'عیب‌یابی شبکه' 'منابع سرور' 'تحلیل محدودیت‌ها' 'پیکربندی پنل وی‌پی‌ان' 'تحلیل ظرفیت' 'گره‌های پایش' 'نمایش گزارش‌ها' 'پیکربندی' 'به‌روزرسانی INM-MONITOR' 'تغییر زبان' 'حذف INM-MONITOR' 'داشبورد' 'بررسی منابع بیرونی' 'قواعد هشدار' 'وضعیت تلگرام' 'پشتیبان پایگاه داده' 'بازیابی پایگاه داده' 'بازگشت نسخه' 'خروج')
say(){ if [[ $lang == fa ]]; then printf '%s ' "$2"; else printf '%s ' "$1"; fi; }
start(){
    case $(cat mode) in
        standalone) cmd=("$engine" run --config "$root/config.toml");;
        central) cmd=("$engine" receiver);;
        agent) cmd=("$root/current/inm-agent" run);;
        *) return 1;;
    esac
    systemd-run --user --collect --unit="$unit" --working-directory="$root" -p NoNewPrivileges=yes -p UMask=0077 "${cmd[@]}"
}
stop_unit(){
    [[ $(systemctl --user show -p WorkingDirectory --value "$unit") == "$root" ]] || return 1
    systemctl --user stop "$unit"
}
action(){
    case $1 in
        01|1) start;;
        02|2) stop_unit;;
        03|3) stop_unit && start;;
        04|4) systemctl --user --no-pager status "$unit";;
        05|5) say 'Configured checks. Ctrl+C to stop' 'آزمایش‌های تنظیم‌شده؛ توقف با Ctrl+C'; printf '\n'; "$engine" run --config config.toml;;
        06|6) "$engine" snapshot;;
        07|7) say 'Evidence file' 'مسیر پرونده شواهد'; read -r file; "$engine" diagnose "$file";;
        08|8) say 'Edit panel.toml using the panel guide. Never enter a token here.' 'طبق راهنمای پنل فایل panel.toml را ویرایش کنید. توکن وارد نکنید.'; printf '\n'; vi panel.toml;;
        09|9) "$engine" capacity;;
        10) case $(cat mode) in
            agent) current/inm-agent status;;
            central) "$engine" nodes;;
            *) say 'Unavailable in standalone mode' 'در حالت محلی در دسترس نیست'; printf '\n';;
            esac;;
        11) journalctl --user --no-pager -u "$unit" -n 40;;
        12) case $(cat mode) in
            standalone) vi config.toml && "$engine" config validate --config config.toml;;
            agent) vi agent.toml;;
            central) vi listen;;
            esac;;
        13) say 'Trusted revision or rollback' 'شناسه معتبر یا rollback'; read -r sha
            if [[ $sha == rollback ]]; then current/install.sh --rollback; else current/install.sh --update "$sha"; fi;;
        14) if [[ $lang == fa ]]; then echo en >language; else echo fa >language; fi;;
        15) say 'Type REMOVE to keep settings and uninstall' 'برای حذف و حفظ تنظیمات REMOVE را وارد کنید'; read -r confirm
            if [[ $confirm == REMOVE ]]; then current/uninstall.sh && exit 0; fi;;
        16) current/inm-monitor dashboard info;;
        17) "$engine" external external.toml;;
        18) vi alerts.toml;;
        19) "$engine" telegram status;;
        20) current/inm-monitor dashboard backup;;
        21) current/inm-monitor dashboard restore;;
        22) current/install.sh --rollback;;
        00|0) exit 0;;
        *) return 1;;
    esac
}
while :; do
    lang=$(cat language)
    labels=("${en[@]}")
    if [[ $lang == fa ]]; then labels=("${fa[@]}"); fi
    if [[ ! -v NO_COLOR && ${TERM:-dumb} != dumb ]]; then printf '\033[1;36m'; fi
    printf '\n+--- INM-MONITOR ---+\nMonitor. Detect. Understand.\n@aqabolbol\n'
    if [[ ! -v NO_COLOR && ${TERM:-dumb} != dumb ]]; then printf '\033[0m'; fi
    say 'Role' 'نقش'; cat mode
    if systemctl --user is-active --quiet "$unit" 2>/dev/null; then say 'Unit active' 'سرویس فعال'; else say 'Unit inactive or unavailable' 'سرویس غیرفعال یا ناموجود'; fi
    printf '\n'
    if ! systemctl --user show -p Version >/dev/null 2>&1; then
        say '01–04 unavailable without user systemd' 'گزینه‌های ۰۱ تا ۰۴ بدون systemd کاربر در دسترس نیستند'; printf '\n'
    fi
    for i in {1..22} 0; do printf '%02d  %s\n' "$i" "${labels[(i+22)%23]}"; done
    read -rp '> ' answer || exit 0
    if ! action "$answer"; then say 'Failed or unavailable' 'ناموفق یا ناموجود'; printf '\n'; fi
done
