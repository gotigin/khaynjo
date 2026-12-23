#!/usr/bin/env bash
# Regenerate patches/makepad/android-activity-bridge.patch.
#
# The patch is the difference between what apply-android-activity-bridge.sh's
# snippet / copy steps leave in a pristine cargo-makepad checkout and the
# files listed in FILES below as they are in MAKEPAD_ROOT now (the activity
# and compile.rs edits, the Play target API in sdk.rs / mod.rs and the .webp
# type in the wasm server). Edit the
# files in MAKEPAD_ROOT (the tree you build Android with), run this, commit the
# patch. Bash + git + diff only.
#
#   ./scripts/make-android-bridge-patch.sh
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
# shellcheck source=android-env.sh
source "$ROOT/scripts/android-env.sh"
resolve_makepad_root
# Keep in step with BRIDGE_FILES in apply-android-activity-bridge.sh.
FILES=(
  tools/cargo_makepad/src/android/compile.rs
  tools/cargo_makepad/src/android/java/dev/makepad/android/MakepadActivity.java
  tools/cargo_makepad/src/android/mod.rs
  tools/cargo_makepad/src/android/sdk.rs
  tools/cargo_makepad/src/wasm/compile.rs
)
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
for f in "${FILES[@]}"; do
  mkdir -p "$TMP/$(dirname "$f")"
  git -C "$MAKEPAD_ROOT" show "HEAD:$f" > "$TMP/$f"
done
mkdir -p "$TMP/tools/cargo_makepad/src/android/res/values"
# The steps that are not part of the patch, on the pristine copy.
KUMKAJ_BRIDGE_NO_PATCH=1 MAKEPAD_ROOT="$TMP" bash "$ROOT/scripts/apply-android-activity-bridge.sh" >/dev/null
OUT="$ROOT/patches/makepad/android-activity-bridge.patch"
: > "$OUT"
for f in "${FILES[@]}"; do
  diff -u --label "a/$f" --label "b/$f" "$TMP/$f" "$MAKEPAD_ROOT/$f" >> "$OUT" || true
done
echo "wrote $OUT ($(wc -l < "$OUT") lines)"
