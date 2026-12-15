# ثبت امن عامل · [English](AGENT.md)

[نصب](INSTALL.fa.md) را برای نقش مرکزی و عامل روی حساب‌های جدا انجام دهید. انتقال فایل باید با کانال مورد اعتماد انجام شود. کلید خصوصی را هرگز منتقل نکنید. ثبت اولیه با دخالت مدیر و بدون رابط شبکه عمومی است.

یک بار روی سرور مرکزی

```bash
umask 077
export PATH="$HOME/.local/bin:$PATH"
cd "$HOME/.local/share/inm-monitor"
inm-monitor central-init
```

یک بار روی عامل

```bash
umask 077
export PATH="$HOME/.local/bin:$PATH"
cd "$HOME/.local/share/inm-monitor"
inm-agent keygen
```

فایل agent.pub را با نام iran1.pub به پوشه مرکزی منتقل و اثر انگشت را مستقل بررسی کنید. روی مرکز شناسه و مکان یکتا با حروف کوچک تعیین کنید. مجوز یک‌بارمصرف ده دقیقه اعتبار دارد. وضعیت موفق هر دو دستور را بررسی کنید.

```bash
set -o pipefail
inm-monitor invite iran1 iran | inm-monitor enroll iran1 iran1.pub > iran1.pem
inm-monitor nodes
inm-monitor receiver
```

فایل iran1.pem را با نام agent.pem و فایل ca.pem را با همان نام به عامل برسانید. اثر انگشت مرجع را از مسیر دیگری تأیید کنید. نشانی نمونه را با IP واقعی و مجاز جایگزین کنید. فقط برای مقصد خصوصی مجاز allow_private=true را قرار دهید. پیش از اجرای گیرندهٔ راه دور [تنظیم listen](DISTRIBUTED_MONITORING.fa.md) ضروری است.

```bash
cat >agent.toml <<'CONFIG'
node = "iran1"
ip = "192.0.2.1"
port = 9443
allow_private = false
max_batches = 32
max_bytes = 2097152
retention_secs = 3600
CONFIG
inm-agent run
```

با `inm-agent status` روی عامل و `inm-monitor nodes iran1` روی مرکز وضعیت را ببینید. با Ctrl+C متوقف کنید. برای تعویض کلید، عامل را متوقف کنید، کلیدهای قبلی را به محل امن منتقل کنید و keygen و ثبت را با همان شناسه تکرار کنید. صدور مجدد، گواهی قبلی و سابقه گیرنده را جایگزین می‌کند. برای لغو فوری از `inm-monitor revoke iran1` استفاده کنید. در صورت از دست دادن شمارنده ثبت مجدد لازم است.

اعتبار گواهی‌ها ۳۶۵ روز و مرجع ۷۳۰ روز است. کلید ca.key را خارج از زمان امضا آفلاین نگه دارید. برنامه فایل‌ها را رمزگذاری نمی‌کند. از فضای ذخیره‌سازی رمزگذاری‌شده و حساب کم‌دسترسی استفاده کنید.
