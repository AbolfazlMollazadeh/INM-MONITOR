#!/usr/bin/env bash
# Experimental RC1 bootstrap; run as a dedicated non-root user.
set -eu
umask 077
if [ "$(id -u)" -eq 0 ]; then
  echo "Run as a dedicated non-root user." >&2
  exit 1
fi
mode=${1:-standalone}
lang=${2:-en}
case "$mode" in standalone|central|agent) ;; *) exit 2 ;; esac
case "$lang" in en|fa) ;; *) exit 2 ;; esac
case "$(uname -m)" in
  x86_64) arch=amd64; hash=631604138db002f45d9b65f11d78def25b1230b96c181a6a289216ef8be0d079 ;;
  aarch64) arch=arm64; hash=d54d60b3052ff06c3b58d996b0e16f04223f7a95e255b8a5817c408e8a1ff668 ;;
  *) echo "Unsupported architecture" >&2; exit 1 ;;
esac
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
cd "$work"
curl -fsSL --proto '=https' --proto-redir '=https' -o inm.tgz "https://github.com/AbolfazlMollazadeh/INM-MONITOR/releases/download/v0.1.0-rc.1/inm-monitor-0.1.0-experimental-f8986a140c00-$arch.tar.gz"
printf '%s  inm.tgz\n' "$hash" | sha256sum -c -
tar xzf inm.tgz
bash bundle/setup.sh f8986a140c008c4be5b7457f414c0a224d9f279e "$mode" "$lang"
