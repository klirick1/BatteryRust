#!/usr/bin/env bash
set -euo pipefail
root="$(cd "$(dirname "$0")" && pwd)"
version="$(sed -n 's/^version=//p' "$root/module/module.prop")"
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]
key="${BATTERY_RUST_SIGNING_KEY:-$root/.release-keys/release.pem}"
test -f "$key" || { echo "Signing key missing" >&2; exit 1; }
pub="$(openssl pkey -in "$key" -pubout -outform DER | tail -c 32 | od -An -tx1 | tr -d ' \n')"
expected="$(od -An -tx1 "$root/src/release-public-key.bin" | tr -d ' \n')"
test "$pub" = "$expected" || { echo "Signing key does not match embedded public key" >&2; exit 1; }
cd "$root/releases"
zip="BatteryRust-X00TD-v${version}.zip"
test -f "$zip"
sha256sum "$zip" > "SHA256SUMS.txt"
openssl pkeyutl -sign -rawin -inkey "$key" -in SHA256SUMS.txt -out SHA256SUMS.txt.sig
