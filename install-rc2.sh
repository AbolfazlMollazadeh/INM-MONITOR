#!/usr/bin/env bash
# Download only the reviewed native RC2 bundle. Setup drops root privileges.
set -euo pipefail
umask 077
mode=${1:-standalone}
lang=${2:-en}
case "$mode" in standalone|central|agent) ;; *) exit 2 ;; esac
case "$lang" in en|fa) ;; *) exit 2 ;; esac
case "$(uname -m)" in
  x86_64) arch=amd64; hash=75a138c57c3b4df9eec0628ebf2578479b058bd54d7337ce367ee5b6ee99aa09 ;;
  aarch64) arch=arm64; hash=ea356947a54cec61fbc751b3ac4dc59b6213adc9c7d196da1bc5030d71a80540 ;;
  *) echo "Unsupported architecture" >&2; exit 1 ;;
esac
case "$(getconf GNU_LIBC_VERSION)" in
  "glibc "*) version=$(getconf GNU_LIBC_VERSION); version=${version#glibc } ;;
  *) exit 1 ;;
esac
[[ $(printf '%s\n' 2.35 "$version" | sort -V | head -1) == 2.35 ]] || { echo "Unsupported glibc. No system changes made." >&2; exit 1; }
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
cd "$work"
curl -fsSL --proto '=https' --proto-redir '=https' -o inm.tgz "https://github.com/AbolfazlMollazadeh/INM-MONITOR/releases/download/v0.1.0-rc.2/inm-monitor-0.1.0-experimental-a5ead0ff577c-$arch.tar.gz"
printf '%s  inm.tgz\n' "$hash" | sha256sum -c -
tar xzf inm.tgz
bash bundle/setup.sh a5ead0ff577ca115ecad7d54a2f6a1cd261b07b4 "$mode" "$lang"
