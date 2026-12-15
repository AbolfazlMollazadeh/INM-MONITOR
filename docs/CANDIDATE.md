# Experimental package verification · بررسی بسته آزمایشی

Build on a clean native Linux runner with Python 3.11+, Rust 1.85.0, libssl-dev and the [build prerequisites](INSTALL.md). Run `python3 release/package.py /tmp/packages` and `bash tests/bundle.sh /tmp/packages/*.tar.gz` for one archive. The archive includes binaries, source, service definition, templates, local web assets, inventory, license notices and internal SHA-256 manifest. The source checkout must be trusted. No bit-for-bit reproducibility claim. External system packages are not bundled.

Use only an artifact matching a reviewed Git revision and native architecture. Verify before extraction. A checksum downloaded alongside the archive alone is insufficient. Supply ARCHIVE and REV from the release record. Validate the digest with GitHub artifact attestation and require the expected source revision with a current GitHub CLI. If verification fails or attestations are unavailable, use the pinned Git source installation in [INSTALL.md](INSTALL.md).

```bash
set -eu
gh attestation verify "$ARCHIVE" --repo AbolfazlMollazadeh/INM-MONITOR --signer-workflow AbolfazlMollazadeh/INM-MONITOR/.github/workflows/candidate.yml --source-digest "$REV"
d=$(mktemp -d)
tar xzf "$ARCHIVE" -C "$d"
bash "$d/bundle/setup.sh" "$REV" standalone en
```

Setup offers dependency installation only with explicit consent. Use a dedicated non-root user. The included user service definition is inactive until requested. For a transient service use inm-monitor dashboard start. Use backup before upgrades. See [recovery](../CHANGELOG.md). Do not expose this service publicly. No stable release or automatic deployment.

قبل از باز کردن بسته، گواهی ساخت را برای مخزن و نسخه دقیق تأیید کنید. اگر بررسی موفق نبود، از روش ساخت [نسخه ثابت](INSTALL.fa.md) استفاده کنید. نصب وابستگی‌ها نیاز به تأیید صریح دارد. با حساب عادی اختصاصی نصب کنید. سرویس دائمی خودکار فعال نمی‌شود. ابتدا نسخه پشتیبان بگیرید و داشبورد آزمایشی را فقط با تونل امن باز کنید.
