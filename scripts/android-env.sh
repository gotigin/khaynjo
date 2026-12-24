#!/usr/bin/env bash
# Shared Android env for each app's package-android.sh / android-dev.sh.
# shellcheck disable=SC2034

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

resolve_makepad_root() {
  if [[ -n "${MAKEPAD_ROOT:-}" && -d "$MAKEPAD_ROOT/tools/cargo_makepad" ]]; then
    return 0
  fi
  MAKEPAD_ROOT=""
  local c
  for c in \
    "$ROOT/vendor/makepad-full" \
    "$ROOT/../makepad" \
    "$HOME/.cargo/git/checkouts/makepad-ec2f134f34cd9f98/915ce7c" \
    "$HOME/.cargo/git/checkouts/makepad-ec2f134f34cd9f98/a4ea253"; do
    if [[ -d "$c/tools/cargo_makepad" ]]; then
      MAKEPAD_ROOT="$c"
      break
    fi
  done
  if [[ -z "$MAKEPAD_ROOT" && -d "$HOME/.cargo/git/checkouts/makepad-ec2f134f34cd9f98" ]]; then
    while IFS= read -r c; do
      if [[ -d "$c/tools/cargo_makepad" ]]; then
        MAKEPAD_ROOT="$c"
        break
      fi
    done < <(ls -1dt "$HOME/.cargo/git/checkouts/makepad-ec2f134f34cd9f98"/* 2>/dev/null || true)
  fi
  # The Android bridge (apply-android-activity-bridge.sh) is written against
  # the MAKEPAD_REV that scripts/setup-makepad.sh pins, so a missing tree is
  # fetched at that commit, never at Makepad's moving main: main once meant a
  # fresh checkout built a Play package with targetSdk 35 that Play refuses.
  local rev
  rev="$(sed -n 's/^MAKEPAD_REV="\([0-9a-f]*\)".*/\1/p' "$ROOT/scripts/setup-makepad.sh" | head -1)"
  if [[ -z "${MAKEPAD_ROOT:-}" || ! -d "$MAKEPAD_ROOT/tools/cargo_makepad" ]]; then
    echo "Fetching Makepad ${rev:0:7} into vendor/makepad-full for cargo-makepad…"
    mkdir -p "$ROOT/vendor/makepad-full"
    git -C "$ROOT/vendor/makepad-full" init -q
    git -C "$ROOT/vendor/makepad-full" fetch -q --depth 1 https://github.com/makepad/makepad.git "$rev"
    git -C "$ROOT/vendor/makepad-full" checkout -q FETCH_HEAD
    MAKEPAD_ROOT="$ROOT/vendor/makepad-full"
  fi
  if [[ -n "$rev" ]] && git -C "$MAKEPAD_ROOT" rev-parse -q --verify HEAD >/dev/null 2>&1; then
    local head
    head="$(git -C "$MAKEPAD_ROOT" rev-parse HEAD)"
    if [[ "$head" != "$rev" ]]; then
      echo "warning: $MAKEPAD_ROOT is at ${head:0:7}, not MAKEPAD_REV ${rev:0:7} (scripts/setup-makepad.sh)." >&2
      echo "  The Android bridge is made for ${rev:0:7}; store builds should use it." >&2
    fi
  fi
}

# Real API migrations (associated MAX/MIN, Atomic::try_update) on the
# cargo-makepad tree and the app path-dep — not allow(deprecated).
fix_makepad_android_deprecations() {
  local app_makepad="$ROOT/vendor/makepad"
  if [[ -d "$app_makepad" && "$MAKEPAD_ROOT" != "$app_makepad" ]]; then
    "$ROOT/scripts/fix-makepad-rust-deprecations.sh" "$MAKEPAD_ROOT" "$app_makepad"
  else
    "$ROOT/scripts/fix-makepad-rust-deprecations.sh" "$MAKEPAD_ROOT"
  fi
}

# cargo-makepad installs INTO --sdk-path (ANDROID_HOME), not under tools/cargo_makepad.
# These match ANDROID_SDK_URLS_33 in vendor/makepad-full/tools/cargo_makepad/src/android/sdk.rs
android_toolchain_ready() {
  local sdk="$1"
  [[ -x "$sdk/platform-tools/adb" ]] \
    && [[ -d "$sdk/build-tools/33.0.1" ]] \
    && [[ -d "$sdk/platforms/android-33-ext4" || -d "$sdk/platforms/android-33" ]] \
    && [[ -d "$sdk/ndk/28.2.13676358" ]] \
    && [[ -x "$sdk/openjdk/bin/java" || -x "$sdk/openjdk/jdk-17.0.2/bin/java" ]] \
    && [[ -f "$sdk/bundletool/bundletool.jar" ]]
}

ensure_rust_android_target() {
  # KUMKAJ_ANDROID_ABI=all (the Play bundle's default since 1.0.11) builds
  # every ABI, so 32-bit phones get the app too; it needs every Rust target.
  local targets=(aarch64-linux-android) t installed
  if [[ "${KUMKAJ_ANDROID_ABI:-aarch64}" == "all" ]]; then
    targets+=(armv7-linux-androideabi i686-linux-android x86_64-linux-android)
  fi
  installed="$(rustup target list --installed 2>/dev/null)"
  for t in "${targets[@]}"; do
    if ! grep -qx "$t" <<<"$installed"; then
      echo "Adding rustup target $t…"
      rustup target add "$t"
    fi
  done
}

# Only call cargo-makepad install-toolchain when ANDROID_HOME is missing pieces.
# That command always re-downloads zips — never run it "just in case".
ensure_android_toolchain() {
  local sdk="$1"
  ensure_rust_android_target
  if android_toolchain_ready "$sdk"; then
    echo "Android toolchain already present under $sdk — skipping download."
    return 0
  fi
  echo "Android toolchain incomplete under $sdk — running install-toolchain once…"
  echo "  (missing one of: platform-tools/adb, build-tools/33.0.1, platforms/android-33*, ndk/28.2.13676358, openjdk, bundletool)"
  cargo run --manifest-path "$MAKEPAD_ROOT/tools/cargo_makepad/Cargo.toml" --release -- \
    android --sdk-path="$sdk" install-toolchain
}

android_pkg_opts() {
  local sdk="$1"
  # The app's ids, from load_kumkaj_env (no default: never another app's id).
  local pkg="${KUMKAJ_APP_ID:?load_kumkaj_env first (KUMKAJ_APP_ID)}"
  local label="${KUMKAJ_APP_LABEL:?load_kumkaj_env first (KUMKAJ_APP_LABEL)}"
  ANDROID_PKG_OPTS=(
    --package-name="$pkg"
    --app-label="$label"
    --abi="${KUMKAJ_ANDROID_ABI:-aarch64}"
    --sdk-path="$sdk"
  )
  echo "Android package: $pkg ($label)"
}

# Release builds: do **not** pass `--version-code=auto` (YYYYMMDDHH).
# New app / new application id: start version_code at 1 in that app's
# Cargo.toml. Bump +1 per Play upload manually. Never seed with dates or
# timestamps — they burn Play's 2_100_000_000 ceiling and warn
# "significantly higher than previous". cargo-makepad reads
# package.metadata.makepad.android.version_code. See docs/DEV.md and
# apps/khaynjo/docs/PUBLISH_PLAY_STORE.md.
android_release_opts() {
  :
}

# Release signing. An Android update installs only over an app signed with
# the same key, and uninstalling to get past a key change deletes the books
# on that device — so packages for shops are signed with the app's own
# release key. cargo-makepad's `build` always signs with Makepad's bundled
# debug key; android_release_sign re-signs the APK in place.
#
# Release signing. An Android update installs only over an app signed with
# the same key, and uninstalling to get past a key change deletes the books
# on that device — so packages for shops are signed with the app's own
# release key. cargo-makepad's `build` always signs with Makepad's bundled
# debug key; android_release_sign re-signs the APK in place.
#
# Defaults (no env required when these files exist) — same idea as Ghalbol
# ($HOME/ghalbol-release.jks):
#   $HOME/<app>-release.jks            production / Play upload keystore
#   $HOME/<app>-release.jks.password   store+key password (mode 600, one line)
#   $HOME/<app>-release.jks.makepad    alias sidecar (optional; else "upload")
# where <app> is the lowercased product label (khaynjo, moklanjo, …) from
# KUMKAJ_APP_LABEL, else the basename of KUMKAJ_APP_DIR.
#
# Debug fingerprint helper default (Android SDK):
#   $HOME/.android/debug.keystore  (alias androiddebugkey)
#
# Optional overrides:
#   KUMKAJ_ANDROID_KEYSTORE       keystore path
#   KUMKAJ_ANDROID_KEYSTORE_PASS  password (else read from <keystore>.password)
#   KUMKAJ_ANDROID_KEY_ALIAS      default: sibling <path>.makepad alias, else "upload"
#
# Keep the keystore and its password file outside the repo, backed up: a lost
# key means no more updates for installed devices.

# Resolved path for the production/upload keystore (file need not exist yet).
android_release_keystore_path() {
  if [[ -n "${KUMKAJ_ANDROID_KEYSTORE:-}" ]]; then
    printf '%s\n' "$KUMKAJ_ANDROID_KEYSTORE"
    return 0
  fi
  local slug=""
  if [[ -n "${KUMKAJ_APP_LABEL:-}" ]]; then
    slug="$(printf '%s' "$KUMKAJ_APP_LABEL" | tr '[:upper:]' '[:lower:]' | tr -d '[:space:]')"
  elif [[ -n "${KUMKAJ_APP_DIR:-}" ]]; then
    slug="$(basename "$KUMKAJ_APP_DIR")"
  else
    slug="kumkaj"
  fi
  printf '%s\n' "${HOME}/${slug}-release.jks"
}

# True when a usable release keystore file is available; exports
# KUMKAJ_ANDROID_KEYSTORE to the resolved path for callers.
android_release_keystore_set() {
  local ks
  ks="$(android_release_keystore_path)"
  export KUMKAJ_ANDROID_KEYSTORE="$ks"
  [[ -f "$ks" ]]
}

# Password from env, else sibling `<keystore>.password` (trim trailing newlines).
android_release_keystore_pass() {
  if [[ -n "${KUMKAJ_ANDROID_KEYSTORE_PASS:-}" ]]; then
    printf '%s\n' "$KUMKAJ_ANDROID_KEYSTORE_PASS"
    return 0
  fi
  local ks passfile
  ks="${KUMKAJ_ANDROID_KEYSTORE:-$(android_release_keystore_path)}"
  passfile="${ks}.password"
  if [[ -f "$passfile" ]]; then
    # Single-line password file; strip a trailing newline only.
    tr -d '\r' <"$passfile" | sed -z 's/\n$//'
    return 0
  fi
  return 1
}

android_key_alias() {
  local alias="${KUMKAJ_ANDROID_KEY_ALIAS:-}"
  local ks="${KUMKAJ_ANDROID_KEYSTORE:-$(android_release_keystore_path)}"
  if [[ -z "$alias" && -f "${ks}.makepad" ]]; then
    alias="$(sed -n 's/^[[:space:]]*alias[[:space:]]*=[[:space:]]*"\{0,1\}\([^"]*\)"\{0,1\}[[:space:]]*$/\1/p' "${ks}.makepad" | head -1)"
  fi
  echo "${alias:-upload}"
}

android_release_sign() {
  local apk="$1" sdk="$2"
  if ! android_release_keystore_set; then
    echo "NOTE: $(basename "$apk") is signed with Makepad's debug key — fine to try out," >&2
    echo "      not for shops. Create \$HOME/<app>-release.jks and \$HOME/<app>-release.jks.password" >&2
    echo "      (e.g. khaynjo-release.jks) — or set KUMKAJ_ANDROID_KEYSTORE / _PASS." >&2
    return 0
  fi
  local pass
  if ! pass="$(android_release_keystore_pass)"; then
    echo "Release keystore found at $KUMKAJ_ANDROID_KEYSTORE but no password:" >&2
    echo "  put it in ${KUMKAJ_ANDROID_KEYSTORE}.password (mode 600) or set KUMKAJ_ANDROID_KEYSTORE_PASS" >&2
    return 1
  fi
  local java="$sdk/openjdk/bin/java"
  [[ -x "$java" ]] || java="$sdk/openjdk/jdk-17.0.2/bin/java"
  local signer="$sdk/build-tools/33.0.1/lib/apksigner.jar"
  # The password goes through the environment, never the command line.
  KUMKAJ_KS_PASS="$pass" "$java" -jar "$signer" sign \
    --ks "$KUMKAJ_ANDROID_KEYSTORE" --ks-key-alias "$(android_key_alias)" \
    --ks-pass env:KUMKAJ_KS_PASS --key-pass env:KUMKAJ_KS_PASS "$apk"
  "$java" -jar "$signer" verify --print-certs "$apk" | grep -m1 "certificate DN" || true
  echo "Signed with the release key: $apk ($KUMKAJ_ANDROID_KEYSTORE)"
}

# Signing options for build-aab: the release key when present (password through
# MAKEPAD_KEYSTORE_PASS), else nothing — cargo-makepad then uses its debug
# key, which Play rejects.
android_aab_sign_opts() {
  ANDROID_AAB_SIGN_OPTS=()
  if android_release_keystore_set; then
    local pass
    if ! pass="$(android_release_keystore_pass)"; then
      echo "Release keystore found at $KUMKAJ_ANDROID_KEYSTORE but no password:" >&2
      echo "  put it in ${KUMKAJ_ANDROID_KEYSTORE}.password (mode 600) or set KUMKAJ_ANDROID_KEYSTORE_PASS" >&2
      return 1
    fi
    export MAKEPAD_KEYSTORE_PASS="$pass"
    ANDROID_AAB_SIGN_OPTS=(--keystore="$KUMKAJ_ANDROID_KEYSTORE" --keystore-key-alias="$(android_key_alias)")
  fi
}

# Crash / ANR symbolication for Makepad/Rust Android (Play + local, prod + dev).
#
# 1) native-debug-symbols.zip — ABI folders with unstripped .so (symtab).
#    Play: upload with the AAB (⋮ → Upload native debug symbols) so vitals
#    show Rust function names. Local: unzip and ndk-stack -sym …/arm64-v8a
#    against a tombstone from a shop device or a *.debug install of that build.
# 2) mapping.txt — identity ProGuard map of the Java shell. Makepad uses D8
#    without R8 minify/obfuscate (class names stay readable); Play still warns
#    "no deobfuscation file". An identity map clears the nag.
#
# Docs: apps/khaynjo/docs/PUBLISH_PLAY_STORE.md § Useful in production and development.
#
# Usage: android_write_play_crash_files <libs_root> <aab> <out_dir>
#   libs_root: …/makepad-android-aab/<crate>/lib  (arm64-v8a/libmakepad.so …)
#   aab:       the signed .aab (for dex → class list)
#   out_dir:   package folder (e.g. dist/khaynjo-android)
android_write_play_crash_files() {
  local libs_root="$1"
  local aab="$2"
  local out_dir="$3"
  if [[ -z "$libs_root" || -z "$aab" || -z "$out_dir" ]]; then
    echo "android_write_play_crash_files: need <libs_root> <aab> <out_dir>" >&2
    return 1
  fi
  if [[ ! -d "$libs_root" ]]; then
    echo "android_write_play_crash_files: libs root missing: $libs_root" >&2
    return 1
  fi
  if [[ ! -f "$aab" ]]; then
    echo "android_write_play_crash_files: AAB missing: $aab" >&2
    return 1
  fi
  mkdir -p "$out_dir"

  # Absolute paths: the zip runs after `cd "$stage/symbols"`.
  local zip_out map_out stage
  zip_out="$(cd "$out_dir" && pwd)/native-debug-symbols.zip"
  map_out="$(cd "$out_dir" && pwd)/mapping.txt"
  stage="$(mktemp -d "${TMPDIR:-/tmp}/kumkaj-play-symbols.XXXXXX")"

  # --- native debug symbols ---
  local abi so_count=0
  for abi in arm64-v8a armeabi-v7a x86 x86_64; do
    if [[ -d "$libs_root/$abi" ]] && find "$libs_root/$abi" -maxdepth 1 -name '*.so' | grep -q .; then
      mkdir -p "$stage/symbols/$abi"
      cp -a "$libs_root/$abi"/*.so "$stage/symbols/$abi/"
      so_count=$((so_count + 1))
    fi
  done
  if [[ "$so_count" -eq 0 ]]; then
    echo "android_write_play_crash_files: no ABI .so under $libs_root" >&2
    rm -rf "$stage"
    return 1
  fi
  rm -f "$zip_out"
  (cd "$stage/symbols" && zip -q -r "$zip_out" .)
  echo "Play native debug symbols → $zip_out ($(du -h "$zip_out" | cut -f1))"

  # --- identity mapping from dex (Java shell is not obfuscated) ---
  mkdir -p "$stage/aab"
  unzip -q -o "$aab" "base/dex/*.dex" -d "$stage/aab" 2>/dev/null || true
  local dex
  dex="$(find "$stage/aab" -name 'classes*.dex' | sort | head -1 || true)"
  local sdk="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$HOME/Android/Sdk}}"
  local bt dexdump=""
  bt="$(ls -1 "$sdk/build-tools" 2>/dev/null | sort -V | tail -1 || true)"
  if [[ -n "$bt" && -x "$sdk/build-tools/$bt/dexdump" ]]; then
    dexdump="$sdk/build-tools/$bt/dexdump"
  fi
  {
    echo "# Kumkaj / Makepad identity mapping — Java shell is NOT R8-obfuscated."
    echo "# Play asks for a deobfuscation file; this identity map clears that warning."
    echo "# Generated $(date -u +%Y-%m-%dT%H:%MZ) from $(basename "$aab")"
    echo "#"
  } >"$map_out"
  if [[ -n "$dex" && -n "$dexdump" && -f "$dex" ]]; then
    local cls_file="$stage/classes.txt"
    "$dexdump" "$dex" 2>/dev/null \
      | sed -n "s/^  Class descriptor  : 'L\\(.*\\);'/\\1/p" \
      | tr '/' '.' \
      | sort -u >"$cls_file"
    while IFS= read -r cls; do
      [[ -z "$cls" ]] && continue
      printf '%s -> %s:\n' "$cls" "$cls"
    done <"$cls_file" >>"$map_out"
    local n
    n="$(grep -c ' -> ' "$map_out" || true)"
    echo "Play deobfuscation mapping → $map_out ($n identity classes)"
  else
    echo "# (dexdump unavailable — upload native-debug-symbols.zip; mapping optional)" >>"$map_out"
    echo "Play mapping.txt stub only (dexdump/dex missing); native symbols still written" >&2
  fi
  rm -rf "$stage"
}

# Fail packaging if the Play AAB still bakes R.drawable.makepad_launch_background
# into dex. aapt2 / bundletool remaps that constant onto id/menu_copy and kills
# onCreate on API 26 (Play "keeps stopping"). MakepadLaunchBg lookups by name.
# Usage: android_assert_aab_launch_bg <aab>
android_assert_aab_launch_bg() {
  local aab="$1"
  if [[ -z "$aab" || ! -f "$aab" ]]; then
    echo "android_assert_aab_launch_bg: AAB missing: ${aab:-}" >&2
    return 1
  fi
  local stage dex
  stage="$(mktemp -d "${TMPDIR:-/tmp}/kumkaj-aab-launchbg.XXXXXX")"
  unzip -q -o "$aab" "base/dex/*.dex" -d "$stage" 2>/dev/null || true
  dex="$(find "$stage" -name 'classes*.dex' | sort | head -1 || true)"
  if [[ -z "$dex" || ! -f "$dex" ]]; then
    echo "android_assert_aab_launch_bg: no classes.dex in $aab" >&2
    rm -rf "$stage"
    return 1
  fi
  # Do not use `grep -q` under `set -o pipefail`: grep exits early on match,
  # `strings` then gets SIGPIPE (141) and the pipeline looks like a miss.
  local launch_hits bad_hits
  launch_hits="$(strings "$dex" | grep -cF 'MakepadLaunchBg' || true)"
  if [[ "${launch_hits:-0}" -lt 1 ]]; then
    echo "android_assert_aab_launch_bg: $aab dex lacks MakepadLaunchBg (API-26 Play crash regress)" >&2
    rm -rf "$stage"
    return 1
  fi
  # Bare R.drawable constant path: ResizingLayout still doing setBackgroundResource
  # with a baked 0x7f02xxxx is the known killer. Presence of MakepadLaunchBg.apply
  # is the gate; also refuse the old string if somehow left as a field name only.
  bad_hits="$(strings "$dex" | grep -cF 'setBackgroundResource(R.drawable.makepad_launch_background)' || true)"
  if [[ "${bad_hits:-0}" -gt 0 ]]; then
    echo "android_assert_aab_launch_bg: $aab still references R.drawable.makepad_launch_background" >&2
    rm -rf "$stage"
    return 1
  fi
  rm -rf "$stage"
  echo "AAB launch-bg OK (MakepadLaunchBg present): $(basename "$aab")"
}
