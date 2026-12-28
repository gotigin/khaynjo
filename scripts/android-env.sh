#!/usr/bin/env bash
# Shared Android env for each app's package-android.sh / android-dev.sh.
# shellcheck disable=SC2034

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

# The commit a Makepad tree is at: its git HEAD, or (a cargo git checkout,
# which has no .git) the short commit cargo names its folder after.
makepad_tree_rev() {
  local dir="$1" rev
  rev="$(git -C "$dir" rev-parse HEAD 2>/dev/null || true)"
  if [[ -z "$rev" && "$(basename "$dir")" =~ ^[0-9a-f]{7,40}$ ]]; then
    rev="$(basename "$dir")"
  fi
  printf '%s' "$rev"
}

# Same commit, one of them maybe abbreviated.
makepad_rev_matches() {
  local a="$1" b="$2"
  [[ -n "$a" && -n "$b" && ( "$a" == "$b"* || "$b" == "$a"* ) ]]
}

# MAKEPAD_ROOT: the cargo-makepad tree Android builds use. It must be at
# MAKEPAD_REV (scripts/setup-makepad.sh): the Android bridge is written for
# that commit. A tree at another commit is never used by itself (a release
# build in a git worktree once fell back to an old cargo checkout and the
# bridge did not apply). KUMKAJ_ALLOW_OTHER_MAKEPAD=1 allows one on purpose.
resolve_makepad_root() {
  local rev
  rev="$(sed -n 's/^MAKEPAD_REV="\([0-9a-f]*\)".*/\1/p' "$ROOT/scripts/setup-makepad.sh" | head -1)"
  if [[ -z "$rev" ]]; then
    echo "error: no MAKEPAD_REV in scripts/setup-makepad.sh" >&2
    return 1
  fi
  local how="  Fix: remove MAKEPAD_ROOT (or point it at a tree at ${rev:0:7}); with no tree at
  ${rev:0:7}, this script fetches one into vendor/makepad-full by itself.
  To build with another commit on purpose: KUMKAJ_ALLOW_OTHER_MAKEPAD=1."
  # The bridge script's own scratch copies (no git, no commit) are fine.
  if [[ -n "${KUMKAJ_BRIDGE_INNER:-}" || "${KUMKAJ_BRIDGE_NO_PATCH:-}" == "1" ]] \
    && [[ -n "${MAKEPAD_ROOT:-}" && -d "$MAKEPAD_ROOT/tools/cargo_makepad" ]]; then
    return 0
  fi
  if [[ -n "${MAKEPAD_ROOT:-}" ]]; then
    if [[ ! -d "$MAKEPAD_ROOT/tools/cargo_makepad" ]]; then
      echo "error: MAKEPAD_ROOT=$MAKEPAD_ROOT has no tools/cargo_makepad." >&2
      echo "$how" >&2
      return 1
    fi
    local have
    have="$(makepad_tree_rev "$MAKEPAD_ROOT")"
    if ! makepad_rev_matches "$have" "$rev"; then
      if [[ "${KUMKAJ_ALLOW_OTHER_MAKEPAD:-}" == "1" ]]; then
        echo "warning: MAKEPAD_ROOT=$MAKEPAD_ROOT is at ${have:-an unknown commit}, not MAKEPAD_REV ${rev:0:7} (allowed by KUMKAJ_ALLOW_OTHER_MAKEPAD=1)." >&2
        return 0
      fi
      echo "error: MAKEPAD_ROOT=$MAKEPAD_ROOT is at ${have:-an unknown commit}, not MAKEPAD_REV ${rev:0:7} (scripts/setup-makepad.sh)." >&2
      echo "$how" >&2
      return 1
    fi
    return 0
  fi

  # A git worktree (release builds) gets its own vendor/makepad-full below:
  # the bridge edits the tree it uses, so two checkouts never share one.
  local c have skipped=()
  local candidates=("$ROOT/vendor/makepad-full" "$ROOT/../makepad")
  if [[ -d "$HOME/.cargo/git/checkouts/makepad-ec2f134f34cd9f98" ]]; then
    while IFS= read -r c; do
      candidates+=("$c")
    done < <(ls -1d "$HOME/.cargo/git/checkouts/makepad-ec2f134f34cd9f98"/* 2>/dev/null || true)
  fi
  MAKEPAD_ROOT=""
  for c in "${candidates[@]}"; do
    [[ -d "$c/tools/cargo_makepad" ]] || continue
    have="$(makepad_tree_rev "$c")"
    if makepad_rev_matches "$have" "$rev"; then
      MAKEPAD_ROOT="$c"
      break
    fi
    skipped+=("$c (${have:0:7})")
  done
  if [[ -n "$MAKEPAD_ROOT" ]]; then
    return 0
  fi
  for c in "${skipped[@]}"; do
    echo "note: not using $c: the Android bridge is made for MAKEPAD_REV ${rev:0:7}." >&2
  done

  # None at the pinned commit: fetch it, never Makepad's moving main.
  local dest="$ROOT/vendor/makepad-full"
  if [[ -d "$dest/tools/cargo_makepad" ]]; then
    have="$(makepad_tree_rev "$dest")"
    echo "error: $dest is at ${have:0:7}, not MAKEPAD_REV ${rev:0:7}." >&2
    echo "  Fix: git -C $dest fetch --depth 1 https://github.com/makepad/makepad.git $rev && git -C $dest checkout $rev" >&2
    echo "  (or move vendor/makepad-full under local/ and run again: it is fetched at ${rev:0:7})." >&2
    return 1
  fi
  if [[ -n "$(ls -A "$dest" 2>/dev/null)" ]]; then
    echo "error: $dest exists but is not a Makepad checkout; move it under local/ and run again." >&2
    return 1
  fi
  echo "Fetching Makepad ${rev:0:7} into vendor/makepad-full for cargo-makepad…"
  mkdir -p "$dest"
  git -C "$dest" init -q
  git -C "$dest" fetch -q --depth 1 https://github.com/makepad/makepad.git "$rev"
  git -C "$dest" checkout -q FETCH_HEAD
  MAKEPAD_ROOT="$dest"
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
