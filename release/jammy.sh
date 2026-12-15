#!/usr/bin/env bash
# Native Ubuntu 22.04 build and installation gate, inside the disposable CI container.
set -euo pipefail
export DEBIAN_FRONTEND=noninteractive PATH=/rust/bin:$PATH
apt-get update -qq
apt-get install -y --no-install-recommends build-essential pkg-config libssl-dev python3 python3-tomli git ca-certificates openssl util-linux
getconf GNU_LIBC_VERSION
test "$(getconf GNU_LIBC_VERSION)" = 'glibc 2.35'
rustc -V | grep '^rustc 1.85.0 '
useradd -m builder
cp -a /src /build
chown -R builder:builder /build /output
cd /build
runuser -u builder -- env PATH="$PATH" python3 release/package.py /output
for exe in target/release/inm-{monitor,agent}; do
    max=$(readelf --version-info "$exe" | grep -oE 'GLIBC_[0-9.]+' | sort -Vu | tail -1)
    echo "$exe maximum $max"
    test "$(printf '%s\n' "$max" GLIBC_2.35 | sort -V | tail -1)" = GLIBC_2.35
done
runuser -u builder -- bash tests/bundle.sh /output/*.tar.gz
tar xzf /output/*.tar.gz -C /tmp
rev=$(runuser -u builder -- git rev-parse HEAD)
for trial in 1 2; do
    bash /tmp/bundle/setup.sh "$rev" standalone en </dev/null
    runuser -u inm-monitor -- /var/lib/inm-monitor/.local/bin/inm-monitor doctor
done
