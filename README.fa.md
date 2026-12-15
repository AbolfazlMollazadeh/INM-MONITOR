# INM-MONITOR · [English](README.md)

**Monitor. Detect. Understand.**
[بسته آزمایشی و تأیید اصالت](docs/CANDIDATE.md) · [به‌روزرسانی و بازگشت](CHANGELOG.md)

[بررسی منابع اختیاری و ورود گزارش‌ها](docs/EXTERNAL.fa.md) · [داشبورد خصوصی](docs/DASHBOARD.fa.md) · [تلگرام](docs/TELEGRAM.fa.md)

## نصب RC2 روی اوبونتو ۲۲٫۰۴ و نسخه‌های پشتیبانی‌شده جدیدتر

نصب هر دو معماری در کانتینر اوبونتو ۲۲٫۰۴ آزمایش شد. نیازی به ارتقای glibc نیست. اگر نصب RC1 ناقص ماند، بدون حذف تنظیمات با **همان کاربر** دوباره نصب کنید. اجرای دستور با root حساب جداگانه‌ای می‌سازد و اطلاعات کاربر دیگری را منتقل نمی‌کند. برای مدیریت این حساب از `runuser -u inm-monitor -- /var/lib/inm-monitor/.local/bin/inm-monitor` استفاده کنید. داشبورد را فقط از طریق تونل SSH باز کنید. [بسته‌های RC2](https://github.com/AbolfazlMollazadeh/INM-MONITOR/releases/tag/v0.1.0-rc.2).

```bash
(set -eu; f=$(mktemp); trap 'rm -f -- "$f"' EXIT; curl -fsSL --proto '=https' --proto-redir '=https' https://raw.githubusercontent.com/AbolfazlMollazadeh/INM-MONITOR/87be76436db2ed01c6c74774feed37ca831c4b0d/install-rc2.sh -o "$f"; echo "6ba58308deea5f854aa24c54ed6e16060a82b12a9d85b1f780ec247b2c279dc5  $f" | sha256sum -c -; bash "$f" standalone fa)
```

![داشبورد واقعی](docs/screenshots/overview-fa.png)

[نصب داشبورد](docs/INSTALL.fa.md) · [سازگاری](docs/PANEL_COMPATIBILITY.md) · [تلگرام](docs/TELEGRAM.fa.md) · [حامیان](docs/SPONSORS.md) · [وضعیت عمومی](docs/PUBLIC.md)

[رخدادها](docs/INCIDENTS.fa.md)


ابزار مستقل متن‌باز خانواده INMAPP برای پایش شبکه و زیرساخت، نوشته‌شده با Rust. نسخه آزمایشی برای سرور غیرتولیدی است.

```text
سرور اصلی ← پایش محلی و آزمایش شبکه
پنل مجاز ← خلاصه فقط‌خواندنی
عامل ایران و خارج ← TLS دوطرفه ← مرکز
```

[نصب یک‌فرمانی و دستی، منو، گزارش‌ها، به‌روزرسانی، بازگشت و حذف](docs/INSTALL.fa.md) · [ثبت امن عامل](docs/AGENT.fa.md) · [مثال ایران و خارج](docs/DISTRIBUTED_MONITORING.fa.md)

حالت محلی به عامل یا ثبت همه گره‌ها نیاز ندارد. doctor پیش‌نیازها، snapshot منابع و capacity فشار منابع را بررسی می‌کند. بدون ظرفیت واقعی شبکه یا سقف اتصال، درصد تخمینی تولید نمی‌شود. در حالت فقط API وضعیت میزبان راه دور استنتاج نمی‌شود. برای ورود به منوی فارسی دستور inm-monitor را بدون آرگومان اجرا و گزینه ۱۴ را انتخاب کنید.

برای شبکه خط targets = [] را از config.toml بردارید. فقط نشانی و نام مجاز واقعی خود را جایگزین مثال زیر کنید. سپس `inm-monitor config validate --config config.toml` و `inm-monitor run --config config.toml` را اجرا کنید.

```toml
[[targets]]
name = "web"
group = "international"
protocol = "https"
ip = "192.0.2.1"
host = "example.invalid"
port = 443
interval_secs = 30
deadline_secs = 5
```

[فهرست کامل ۱۳ پنل](docs/PANEL_COMPATIBILITY.md) حفظ شده است. فقط Marzban 0.8.4 و API عمومی با داده آزمایشی بررسی شده‌اند. هیچ اتصال زنده تأیید نشده است. در panel.toml مشخصات زیر را با نشانی مجاز واقعی جایگزین کنید و توکن را فقط از ورودی خصوصی بدهید.

```toml
adapter = "marzban-0.8.4"
host = "panel.example.invalid"
ip = "192.0.2.1"
port = 443
allow_private = false
```

`inm-monitor panel panel.toml < "$CREDENTIALS_DIRECTORY/panel-token"`

آزمایش محلی روی Debian 13 AMD64 انجام شده است. سایر سکوها در انتظار تأیید هستند. داشبورد و اعلان‌ها آزمایشی هستند. نصب‌کننده تولیدی هنوز آماده نیست. [مجوز AGPL-3.0](LICENSE) · [@aqabolbol](https://t.me/aqabolbol)
