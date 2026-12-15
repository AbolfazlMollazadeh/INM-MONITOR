# نصب آزمایشی · [English](INSTALL.md)

برای هر نقش یک حساب عادی جدا در لینوکس بسازید. آزمایش محلی روی Debian 13 با معماری AMD64 انجام شده است. Ubuntu 22.04 و 24.04، Debian 12 و معماری ARM64 هنوز به تأیید نیاز دارند. پیش‌نیازها شامل Bash، Git، ابزار rustup با Rust 1.85.0 یا نسخه پایدار سازگار، کامپایلر C، ابزار pkg-config، بسته libssl-dev، گواهی‌های ریشه، tar، coreutils و util-linux است. برای ویرایش از vi استفاده می‌شود. نصب‌کننده هیچ بسته یا سرویس دائمی نصب نمی‌کند و فایروال و پنل را تغییر نمی‌دهد.

## نصب از نسخه معتبر

شناسه ۴۰ رقمی نسخه را از گزارش انتشار معتبر بگیرید. نقش پیش‌فرض standalone است. برای سرور مرکزی central و برای عامل agent را انتخاب کنید. فعلاً بستهٔ امضاشده نداریم. برنامه از کد همان نسخه و وابستگی‌های قفل‌شده ساخته می‌شود. فهرست SHA-256 محلی تنها برای تشخیص خرابی فایل است.

```bash
export ROLE=standalone
read -rp 'Trusted revision: ' REV
( set -eu; [[ $REV =~ ^[0-9a-f]{40}$ ]]; d=$(mktemp -d); git clone --no-checkout --single-branch -b integration/phases-8-16 https://github.com/AbolfazlMollazadeh/INM-MONITOR.git "$d"; git -C "$d" checkout --detach "$REV"; bash "$d/install.sh" --revision "$REV" --mode "$ROLE" --lang fa )
```

برای نصب تعاملی در نسخه تأییدشده دستور `bash install.sh --revision "$REV"` را اجرا کنید. برای ساخت دستی از `cargo +1.85.0 build --release --workspace --locked` استفاده کنید. فایل‌ها در target/release قرار می‌گیرند. نصب دوباره تنظیمات را حفظ می‌کند.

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

با Ctrl+C خارج شوید. در حالت پیش‌فرض زمان اجرای فرایند پایش می‌شود. برای وضعیت منابع از snapshot استفاده کنید. برای [هدف‌های مجاز شبکه](LOCAL_CHECKS.md)، [خلاصه پنل](PANEL_COMPATIBILITY.md)، [ثبت عامل](AGENT.fa.md) و [پایش توزیع‌شده](DISTRIBUTED_MONITORING.fa.md) راهنماها را بخوانید. توکن را در فایل تنظیمات ذخیره نکنید.

منو فقط در ترمینال تعاملی بدون آرگومان باز می‌شود. NO_COLOR رنگ را غیرفعال می‌کند. گزینه‌های ۰۱ تا ۰۴ واحد موقت systemd کاربر را کنترل می‌کنند. برای گزارش‌ها ۱۱، آزمایش شبکه ۰۵، تنظیمات ۱۲، تغییر زبان ۱۴ و خروج ۰۰ را انتخاب کنید. اجرای مستقیم گزارش‌ها را در stderr می‌نویسد.

قبل از تغییر نسخه سرویس را متوقف و از پوشه خصوصی، کلیدها و شمارنده‌ها نسخه پشتیبان تهیه کنید. برای به‌روزرسانی شناسه کامل تأییدشده را در NEW_TRUSTED_REV قرار دهید. هر فرمان زیر یک عملیات مستقل است. بازگشت فقط فایل اجرایی را عوض می‌کند.

```bash
cd "$HOME/.local/share/inm-monitor"
current/install.sh --update "$NEW_TRUSTED_REV"
current/install.sh --rollback
current/uninstall.sh
```

حذف عادی تنظیمات را حفظ می‌کند. دستور `current/uninstall.sh --purge DELETE` علاوه بر آن config.toml، mode و language را پاک می‌کند. کلیدها و سوابق گره عمداً باقی می‌مانند. پیش از پاک‌سازی دستی اعتبار گره را لغو کنید. هنگام خطا دسترسی پوشه ۰۷۰۰، ساعت، پیش‌نیازها و تنظیمات نقش را بررسی کنید. اعتبارسنجی TLS را خاموش نکنید.

## اجرای داشبورد

برای نصب محلی یا مرکزی پایتون ۳٫۱۰ به بالا با SQLite و SSL و فرمان OpenSSL لازم است. قبل از به‌روزرسانی داشبورد را متوقف کنید. نصب‌کننده فایل‌های رابط، پایگاه داده و گواهی را آماده می‌کند. هیچ رمز پیش‌فرضی وجود ندارد.

```bash
export PATH="$HOME/.local/bin:$PATH"
inm-monitor dashboard admin
inm-monitor dashboard serve
```

روی رایانه خود `ssh -N -L 127.0.0.1:8443:127.0.0.1:8443 USER@VPS` را اجرا کنید. پس از تطبیق اثر انگشت گواهی با خروجی نصب به https://127.0.0.1:8443 بروید. توقف با Ctrl+C است. برای اجرای موقت با systemd کاربر از `inm-monitor dashboard start` و `inm-monitor dashboard stop` استفاده کنید. در حالت متوقف برای حساب بیننده از viewer استفاده کنید. گزینه‌های ۱۶ تا ۲۲ منو برای اطلاعات داشبورد، منابع بیرونی، هشدار، تلگرام، پشتیبان، بازیابی و بازگشت هستند. پشتیبان SQLite شامل حساب‌ها و تاریخچه است. تنظیمات و صف‌ها را جداگانه حفظ کنید. [راهنما](DASHBOARD.fa.md)
