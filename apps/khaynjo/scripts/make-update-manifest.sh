#!/usr/bin/env bash
# Signed "a new Khaynjo is out" file for the app's update check
# (src/app_update.rs). Writes dist/updates/:
#
#   latest.json                     what is newest, per kind of install
#   latest.json.sig                 Ed25519 signature of latest.json (base64)
#   <ver>/Khaynjo-<ver>.msi         copied from dist/ when present
#   <ver>/khaynjo-linux-<ver>-x86_64.tar.gz   made from dist/khaynjo-linux/
#
# The website deploy (sites/khaynjo/scripts/deploy-firebase.sh) publishes
# dist/updates/ at https://khaynjo.com/updates/. The app only believes a
# latest.json signed with the private key whose public half is built into it
# (UPDATE_PUBLIC_KEY). The private key never goes in the repo: by default it
# is local/khaynjo-update-signing.pem (git-ignored).
#
#   apps/khaynjo/scripts/make-update-manifest.sh
#
# Settings (all optional):
#   KHAYNJO_UPDATE_KEY        private key file (PEM, Ed25519)
#   KHAYNJO_UPDATE_BASE       download base, default https://khaynjo.com/updates
#   KHAYNJO_UPDATE_OUT        output folder, default dist/updates
#   KHAYNJO_UPDATE_KINDS      which installs get this version, default
#                             "android msstore msi linux". Leave a store out
#                             until its copy is live there, so nobody is told
#                             about a version they can't get yet.
#                             Empty ("") says nothing is new anywhere.
#   KHAYNJO_UPDATE_MSI        the MSI, default dist/Khaynjo-<ver>.msi
#   KHAYNJO_UPDATE_LINUX_DIR  the Linux package folder, default dist/khaynjo-linux
#   KHAYNJO_UPDATE_APP        app id, default com.khaynjo (com.khaynjo.debug for a
#                             development build)
#   KHAYNJO_UPDATE_VERSION    version to announce, default the one in Cargo.toml
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../../.." && pwd)"
APP="$ROOT/apps/khaynjo"
VER="${KHAYNJO_UPDATE_VERSION:-}"
[[ -n "$VER" ]] || VER="$(awk -F'"' '/^version *=/{print $2; exit}' "$APP/Cargo.toml")"
[[ -n "$VER" ]] || { echo "error: no version in $APP/Cargo.toml" >&2; exit 1; }

KEY="${KHAYNJO_UPDATE_KEY:-$ROOT/local/khaynjo-update-signing.pem}"
BASE="${KHAYNJO_UPDATE_BASE:-https://khaynjo.com/updates}"
BASE="${BASE%/}"
OUT="${KHAYNJO_UPDATE_OUT:-$ROOT/dist/updates}"
KINDS="${KHAYNJO_UPDATE_KINDS-android msstore msi linux}"
MSI="${KHAYNJO_UPDATE_MSI:-$ROOT/dist/Khaynjo-$VER.msi}"
LINUX_DIR="${KHAYNJO_UPDATE_LINUX_DIR:-$ROOT/dist/khaynjo-linux}"
APP_ID="${KHAYNJO_UPDATE_APP:-com.khaynjo}"

for tool in jq openssl sha256sum tar; do
  command -v "$tool" >/dev/null || { echo "error: $tool is needed" >&2; exit 1; }
done
if [[ ! -r "$KEY" ]]; then
  echo "error: can't read the signing key $KEY" >&2
  echo "       (set KHAYNJO_UPDATE_KEY, or restore it from your backup)" >&2
  exit 1
fi

mkdir -p "$OUT/$VER"
entries='{}'

add_store() { # kind
  entries="$(jq -c --arg k "$1" --arg v "$VER" '. + {($k): {version: $v}}' <<<"$entries")"
}

add_package() { # kind file
  local kind="$1" file="$2" name size sum
  name="$(basename "$file")"
  size="$(stat -c %s "$file")"
  sum="$(sha256sum "$file" | awk '{print $1}')"
  entries="$(jq -c --arg k "$kind" --arg v "$VER" --arg u "$BASE/$VER/$name" \
    --arg s "$sum" --argjson n "$size" \
    '. + {($k): {version: $v, url: $u, sha256: $s, size: $n}}' <<<"$entries")"
  echo "  $kind: $name ($size bytes, sha256 $sum)"
}

echo "Update file for Khaynjo $VER -> $OUT"
for kind in $KINDS; do
  case "$kind" in
    android | msstore)
      add_store "$kind"
      echo "  $kind: $VER (the store delivers it)"
      ;;
    msi)
      if [[ ! -f "$MSI" ]]; then
        echo "error: $MSI is missing (apps/khaynjo/scripts/msi.sh), or leave msi out of KHAYNJO_UPDATE_KINDS" >&2
        exit 1
      fi
      cp -f "$MSI" "$OUT/$VER/"
      add_package msi "$OUT/$VER/$(basename "$MSI")"
      ;;
    linux)
      if [[ ! -f "$LINUX_DIR/install.sh" ]]; then
        echo "error: $LINUX_DIR/install.sh is missing (apps/khaynjo/scripts/package-linux.sh), or leave linux out of KHAYNJO_UPDATE_KINDS" >&2
        exit 1
      fi
      tarball="$OUT/$VER/khaynjo-linux-$VER-x86_64.tar.gz"
      tar -C "$(dirname "$LINUX_DIR")" -czf "$tarball" "$(basename "$LINUX_DIR")"
      add_package linux "$tarball"
      ;;
    *)
      echo "error: unknown kind '$kind' (android, msstore, msi, linux)" >&2
      exit 1
      ;;
  esac
done

jq -n --arg v "$VER" --arg p "$(date -u +%Y-%m-%dT%H:%M:%SZ)" --arg a "$APP_ID" --argjson l "$entries" \
  '{app: $a, published: $p, latest: $l}' >"$OUT/latest.json"

openssl pkeyutl -sign -inkey "$KEY" -rawin -in "$OUT/latest.json" \
  | base64 -w0 >"$OUT/latest.json.sig"

# Check the signature with the public key the app has built in.
want="$(awk -F'"' '/^pub const UPDATE_PUBLIC_KEY: &str =/{print $2; exit}' "$APP/src/app_update.rs")"
got="$(openssl pkey -in "$KEY" -pubout -outform DER | tail -c 32 | base64 -w0)"
if [[ -n "$want" && "$want" != "$got" && -z "${KHAYNJO_UPDATE_KEY_IS_TEST:-}" ]]; then
  echo "error: $KEY is not the key the app trusts (app: $want, key: $got)" >&2
  rm -f "$OUT/latest.json.sig"
  exit 1
fi
openssl pkey -in "$KEY" -pubout -out "$OUT/.pub.pem"
base64 -d "$OUT/latest.json.sig" >"$OUT/.sig.bin"
openssl pkeyutl -verify -pubin -inkey "$OUT/.pub.pem" -rawin -in "$OUT/latest.json" \
  -sigfile "$OUT/.sig.bin" >/dev/null
rm -f "$OUT/.pub.pem" "$OUT/.sig.bin"

echo "OK: $OUT/latest.json (+ .sig)"
cat "$OUT/latest.json"
echo
