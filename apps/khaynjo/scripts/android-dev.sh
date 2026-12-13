#!/usr/bin/env bash
# Build, install, and launch THIS app (Khaynjo) on a connected
# Android device/emulator.
# Usage: ./apps/khaynjo/scripts/android-dev.sh
#    or: apps/khaynjo/scripts/android-dev.sh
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
# Development app id / badge + Cargo *debug* profile (debuggable=true).
load_kumkaj_env development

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

# Development = complete local (src/endpoints.rs): this build talks only to the
# local stack — Auth Emulator, cloud API and site pages on this machine
# (env/development.env ports). Default host 127.0.0.1: over USB, adb reverse
# carries those ports from the phone to this machine. A phone on Wi-Fi instead:
# KUMKAJ_DEV_HOST=<this machine's LAN IP> (the stack listens on 0.0.0.0).
export KUMKAJ_DEV_HOST="${KUMKAJ_DEV_HOST:-127.0.0.1}"
# Never fails the build: no adb, no device or a refused reverse only print why.
dev_stack_reverse() {
  local adb="$ANDROID_HOME/platform-tools/adb" sel=() port
  [[ -x "$adb" ]] || adb="$(command -v adb || true)"
  case "$KUMKAJ_DEV_HOST" in
    127.*|localhost|::1|"[::1]") ;;
    *)
      echo "Local stack: the phone reaches it at $KUMKAJ_DEV_HOST (no adb reverse needed)."
      return 0
      ;;
  esac
  if [[ -z "$adb" ]]; then
    echo "Local stack: adb not found — no adb reverse. On Wi-Fi use KUMKAJ_DEV_HOST=<LAN IP>."
    return 0
  fi
  [[ -n "${ANDROID_SERIAL:-}" ]] && sel=(-s "$ANDROID_SERIAL")
  if ! "$adb" "${sel[@]}" get-state >/dev/null 2>&1; then
    echo "Local stack: adb finds no single device${ANDROID_SERIAL:+ $ANDROID_SERIAL} — no adb reverse (set ANDROID_SERIAL, or KUMKAJ_DEV_HOST=<LAN IP> on Wi-Fi)."
    return 0
  fi
  for port in "$KUMKAJ_DEV_AUTH_PORT" "$KUMKAJ_DEV_API_PORT" "$KUMKAJ_DEV_SITE_PORT"; do
    if "$adb" "${sel[@]}" reverse "tcp:$port" "tcp:$port" >/dev/null 2>&1; then
      echo "Local stack: adb ${sel[*]:+${sel[*]} }reverse tcp:$port tcp:$port"
    else
      echo "Local stack: adb reverse tcp:$port failed — the phone will not reach :$port"
    fi
  done
}
echo "Local stack for this build ($KUMKAJ_DEV_HOST — Auth :$KUMKAJ_DEV_AUTH_PORT, API :$KUMKAJ_DEV_API_PORT, site :$KUMKAJ_DEV_SITE_PORT):"
"$ROOT/scripts/dev-stack.sh" khaynjo status || true
echo "Start it: ./sites/khaynjo/scripts/preview-web.sh   (or: scripts/dev-stack.sh khaynjo up)"
dev_stack_reverse

echo "Makepad: $MAKEPAD_ROOT"
echo "ANDROID_HOME: $ANDROID_HOME"
echo "Building + installing + launching (Cargo profile=android-dev, KUMKAJ_ENV=development, debuggable=true)…"
echo "Note: Android has no Splash --hot; each run rebuilds and relaunches."
echo "If adb says unauthorized: unlock the phone and accept the RSA prompt."

# cargo-makepad host tool: --release. App: workspace profile `android-dev`
# (release-speed, still android:debuggable=true — plain `dev` blacks out on
# API 26 before the first GL frame).
exec cargo run --manifest-path "$MAKEPAD_ROOT/tools/cargo_makepad/Cargo.toml" --release -- \
  android "${ANDROID_PKG_OPTS[@]}" run -p kumkaj-khaynjo --profile=android-dev "$@"
