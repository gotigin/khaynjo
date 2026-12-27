#!/usr/bin/env bash
# Khaynjo production APK for Android phones and tablets — the shop's Server
# or a device paired to one: dist/khaynjo-android/kumkaj-khaynjo.apk with the
# production app id. No device needed. For live install on a connected
# device use android-dev.sh (development app id).
#   apps/khaynjo/scripts/package-android.sh
# Signed with the release key when $HOME/khaynjo-release.jks exists and the
# password is in $HOME/khaynjo-release.jks.password (or KUMKAJ_ANDROID_*
# overrides) — see scripts/android-env.sh / docs/PUBLISH_PLAY_STORE.md.
# Also builds the Play bundle dist/khaynjo-android/khaynjo.aab.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../../.." && pwd)"
cd "$ROOT"
export KUMKAJ_APP_DIR="$ROOT/apps/khaynjo"
export KUMKAJ_ENV_DIR="$KUMKAJ_APP_DIR/env"
# shellcheck source=../../../scripts/load-kumkaj-env.sh
source "$ROOT/scripts/load-kumkaj-env.sh"
# shellcheck source=../../../scripts/android-env.sh
source "$ROOT/scripts/android-env.sh"
export KUMKAJ_ROOT="$ROOT"
# Play bundle for every phone: 64-bit and 32-bit ARM (and x86 for emulators).
# Owner's yes, 2026-12-24. Play gives each phone only its own part.
# KUMKAJ_ANDROID_ABI=aarch64 still builds a quick arm64-only package.
export KUMKAJ_ANDROID_ABI="${KUMKAJ_ANDROID_ABI:-all}"
load_kumkaj_env production
resolve_makepad_root
export ANDROID_HOME="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$HOME/Android/Sdk}}"
export ANDROID_SDK_ROOT="$ANDROID_HOME"
if [[ ! -d "$ANDROID_HOME" ]]; then
  echo "Android SDK not found. Set ANDROID_HOME (tried: $ANDROID_HOME)" >&2
  exit 1
fi
ensure_android_toolchain "$ANDROID_HOME"
"$ROOT/scripts/apply-android-activity-bridge.sh"
fix_makepad_android_deprecations
android_pkg_opts "$ANDROID_HOME"
android_release_opts

OUT="$ROOT/dist/khaynjo-android"
# Stage into a fresh folder, then swap over `$OUT` only on success — same
# idea as MSI overwriting dist/Khaynjo-*.msi (no stale leftovers; a failed
# build leaves the previous good package).
STAGE="$ROOT/dist/.khaynjo-android-staging.$$"
rm -rf "$STAGE"
mkdir -p "$STAGE"
LOG="$STAGE/build.log"
cleanup_stage() { rm -rf "$STAGE"; }
trap cleanup_stage EXIT
echo "Makepad: $MAKEPAD_ROOT"
echo "ANDROID_HOME: $ANDROID_HOME"
echo "Building ${KUMKAJ_APP_ID} (${KUMKAJ_APP_LABEL}) release APK…"
set +e
cargo run --manifest-path "$MAKEPAD_ROOT/tools/cargo_makepad/Cargo.toml" --release -- \
  android "${ANDROID_PKG_OPTS[@]}" build -p kumkaj-khaynjo --release 2>&1 | tee "$LOG"
STATUS=${PIPESTATUS[0]}
set -e

# shellcheck source=../../../scripts/cargo-target-dir.sh
source "$ROOT/scripts/cargo-target-dir.sh"
TARGET_DIR="$(cargo_target_dir)"
# cargo-makepad's own output root: <target>/android, except with
# CARGO_TARGET_DIR set, where it writes straight into that folder
# (tools/cargo_makepad/src/android/compile.rs).
if [[ -n "${CARGO_TARGET_DIR:-}" ]]; then
  MP_OUT="$CARGO_TARGET_DIR"
else
  MP_OUT="$TARGET_DIR/android"
fi
# This build's APK: named after the production label (not the dev one,
# not another ABI's leftover).
APK_DIR="$MP_OUT/makepad-android-apk/kumkaj_khaynjo/apk"
APK_LABEL="$(echo "$KUMKAJ_APP_LABEL" | tr -d ' ' | tr '[:upper:]' '[:lower:]').apk"
APK="$APK_DIR/$APK_LABEL"
if [[ ! -f "$APK" ]]; then
  APK="$(find "$APK_DIR" -maxdepth 1 -name '*.apk' -printf '%T@ %p\n' 2>/dev/null | sort -nr | head -1 | cut -d' ' -f2- || true)"
fi
if [[ $STATUS -ne 0 || -z "${APK:-}" || ! -f "$APK" ]]; then
  echo "Android build did not complete (exit $STATUS). See $LOG" >&2
  # Keep previous $OUT; drop staging via trap.
  exit 1
fi
cp -f "$APK" "$STAGE/kumkaj-khaynjo.apk"
android_release_sign "$STAGE/kumkaj-khaynjo.apk" "$ANDROID_HOME"
SIGNED="Makepad's debug key — for trying out only; a shop's devices need the release key"
if android_release_keystore_set; then
  SIGNED="the Khaynjo release key"
  android_aab_sign_opts
  cargo run --manifest-path "$MAKEPAD_ROOT/tools/cargo_makepad/Cargo.toml" --release -- \
    android "${ANDROID_PKG_OPTS[@]}" "${ANDROID_AAB_SIGN_OPTS[@]}" build-aab -p kumkaj-khaynjo --release 2>&1 | tee -a "$LOG"
  AAB="$(find "$MP_OUT/makepad-android-aab/kumkaj_khaynjo" -maxdepth 1 -name '*.aab' -printf '%T@ %p\n' 2>/dev/null | sort -nr | head -1 | cut -d' ' -f2- || true)"
  if [[ -z "$AAB" ]]; then
    echo "Play bundle build did not complete. See $LOG" >&2
    exit 1
  fi
  cp -f "$AAB" "$STAGE/khaynjo.aab"
  echo "Play bundle → $OUT/khaynjo.aab"
  android_assert_aab_launch_bg "$STAGE/khaynjo.aab"
  # Crash symbolication for Play Console (native .so + identity Java mapping).
  AAB_LIBS="$MP_OUT/makepad-android-aab/kumkaj_khaynjo/lib"
  android_write_play_crash_files "$AAB_LIBS" "$STAGE/khaynjo.aab" "$STAGE"
fi
cat > "$STAGE/README.txt" <<EOF
Khaynjo for Android phones and tablets
======================================
App id: ${KUMKAJ_APP_ID}
Label: ${KUMKAJ_APP_LABEL}
Signed with: ${SIGNED}

Install: copy kumkaj-khaynjo.apk to the device and open it (allow installs
from this source), or: adb install -r kumkaj-khaynjo.apk
An update installs over the last one and keeps the books — never uninstall
to update (that deletes the books on the device).

At launch pick what this device is:
  Server Mode — it holds the shop's books (keep the app open, plugged in).
  Client Mode — Find the shop's server → type the pairing code shown on the
  Server (Settings → Extra tills → Allow extra tills) → sign in with your PIN.
The Server can be any device running Khaynjo: Windows, Linux or Android.
First start in Server Mode asks for the Owner PIN — there is no default PIN.

Play Console (with the .aab): also upload native-debug-symbols.zip and
mapping.txt from this folder — see apps/khaynjo/docs/PUBLISH_PLAY_STORE.md.
EOF
cp -f "$ROOT/docs/LAN_QUICK_START.md" "$STAGE/Quick start.txt"
# Atomic replace of the published folder (like MSI overwriting the .msi).
rm -rf "$OUT"
mv "$STAGE" "$OUT"
trap - EXIT
echo "APK → $OUT/kumkaj-khaynjo.apk"
if [[ -f "$OUT/khaynjo.aab" ]]; then
  echo "AAB → $OUT/khaynjo.aab"
  # `if`, not `test && echo`: as the last command a failed test would become
  # the exit status of a package run that worked.
  if [[ -f "$OUT/native-debug-symbols.zip" ]]; then echo "Native debug symbols → $OUT/native-debug-symbols.zip"; fi
  if [[ -f "$OUT/mapping.txt" ]]; then echo "Deobfuscation mapping → $OUT/mapping.txt"; fi
fi
