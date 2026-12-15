# INM-MONITOR · [English](README.md)

**Monitor. Detect. Understand.**
[بسته آزمایشی و تأیید اصالت](docs/CANDIDATE.md) · [به‌روزرسانی و بازگشت](CHANGELOG.md)

[بررسی منابع اختیاری و ورود گزارش‌ها](docs/EXTERNAL.fa.md) · [داشبورد خصوصی](docs/DASHBOARD.fa.md) · [تلگرام](docs/TELEGRAM.fa.md)

## نصب بسته آزمایشی RC1

با کاربر عادی اختصاصی و ابزارهای Bash و curl و tar اجرا کنید. این بسته مربوط به RC1 با پنج خواننده آزمایشی است و تغییرات بعدی شاخه را ندارد. برای اطمینان بیشتر گواهی ساخت را بررسی کنید.

### نصب سریع

```bash
bash <(curl -fsSL https://raw.githubusercontent.com/AbolfazlMollazadeh/INM-MONITOR/5c6b5926d26e8770b55767874e9d6e319e124679/install-rc1.sh) standalone fa
```

### روش دستی با بررسی هش

```bash
(
  set -eu
  umask 077
  case "$(uname -m)" in
    x86_64) arch=amd64; hash=631604138db002f45d9b65f11d78def25b1230b96c181a6a289216ef8be0d079 ;;
    aarch64) arch=arm64; hash=d54d60b3052ff06c3b58d996b0e16f04223f7a95e255b8a5817c408e8a1ff668 ;;
    *) exit 1 ;;
  esac
  cd "$(mktemp -d)"
  curl -fsSL --proto '=https' --proto-redir '=https' -o inm.tgz "https://github.com/AbolfazlMollazadeh/INM-MONITOR/releases/download/v0.1.0-rc.1/inm-monitor-0.1.0-experimental-f8986a140c00-$arch.tar.gz"
  printf '%s  inm.tgz\n' "$hash" | sha256sum -c -
  tar xzf inm.tgz
  bash bundle/setup.sh f8986a140c008c4be5b7457f414c0a224d9f279e standalone fa
)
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
