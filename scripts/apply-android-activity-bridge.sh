#!/usr/bin/env bash
# Insert Kumkaj's activity methods into cargo-makepad's activity: shareText /
# readContentUri (MakepadActivity-share.java), keepScreenOn
# (MakepadActivity-keep-awake.java) and writeContentUri
# (MakepadActivity-write.java). Each snippet goes in only when its method
# is missing, so a checkout bridged before a snippet existed still gets it.
# The Java that ships in the APK lives in MAKEPAD_ROOT, not in vendor/makepad
# (setup-makepad.sh does not copy tools/). Idempotent. Bash only 
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
# shellcheck source=android-env.sh
source "$ROOT/scripts/android-env.sh"
resolve_makepad_root
JAVA="$MAKEPAD_ROOT/tools/cargo_makepad/src/android/java/dev/makepad/android/MakepadActivity.java"

# The cargo-makepad files Kumkaj edits (snippets + android-activity-bridge.patch).
# Keep in step with FILES in make-android-bridge-patch.sh.
BRIDGE_FILES=(
  tools/cargo_makepad/src/android/compile.rs
  tools/cargo_makepad/src/android/java/dev/makepad/android/MakepadActivity.java
  tools/cargo_makepad/src/android/mod.rs
  tools/cargo_makepad/src/android/sdk.rs
  tools/cargo_makepad/src/wasm/compile.rs
)

# A tree bridged by an older version of this script (or edited by hand) can
# be stuck: a snippet whose marker the old patch had renamed is never
# refreshed, and the patch neither applies nor reverses. That is how a Play
# build once shipped without openUrl (in-app sign-in on Android) and with
# targetSdk 35 while the checkout said 36. So: build what these files must
# be from MAKEPAD_ROOT's own pristine HEAD in a scratch copy, and if the live
# files differ, put the expected ones in place (the old ones are kept under
# the git-ignored local/). Every Kumkaj edit to these files comes from this
# script, so nothing of value is lost. Skipped inside that scratch run.
if [[ -z "${KUMKAJ_BRIDGE_INNER:-}" && "${KUMKAJ_BRIDGE_NO_PATCH:-}" != "1" ]] \
  && git -C "$MAKEPAD_ROOT" rev-parse -q --verify HEAD >/dev/null 2>&1; then
  EXP="$(mktemp -d)"
  trap 'rm -rf "$EXP"' EXIT
  for f in "${BRIDGE_FILES[@]}"; do
    mkdir -p "$EXP/$(dirname "$f")"
    git -C "$MAKEPAD_ROOT" show "HEAD:$f" > "$EXP/$f"
  done
  mkdir -p "$EXP/tools/cargo_makepad/src/android/res/values"
  if ! KUMKAJ_BRIDGE_INNER=1 MAKEPAD_ROOT="$EXP" bash "$0" >"$EXP/inner.log" 2>&1; then
    cat "$EXP/inner.log" >&2
    echo "error: the Android bridge does not apply to a pristine cargo-makepad at $(git -C "$MAKEPAD_ROOT" rev-parse --short HEAD)." >&2
    echo "  Is $MAKEPAD_ROOT at the MAKEPAD_REV in scripts/setup-makepad.sh?" >&2
    exit 1
  fi
  STALE=()
  for f in "${BRIDGE_FILES[@]}"; do
    # Pristine (as fetched) is fine: the steps below bridge it as usual.
    if ! cmp -s "$EXP/$f" "$MAKEPAD_ROOT/$f" \
      && ! git -C "$MAKEPAD_ROOT" diff --quiet HEAD -- "$f"; then
      STALE+=("$f")
    fi
  done
  if [[ ${#STALE[@]} -gt 0 ]]; then
    KEEP="$ROOT/local/makepad-full-before-bridge-$(date +%Y-%m-%d-%H%M%S)"
    for f in "${STALE[@]}"; do
      mkdir -p "$KEEP/$(dirname "$f")"
      cp -f "$MAKEPAD_ROOT/$f" "$KEEP/$f"
      cp -f "$EXP/$f" "$MAKEPAD_ROOT/$f"
      echo "Brought $f up to date (old copy in ${KEEP#"$ROOT"/})"
    done
  fi
fi
if [[ ! -f "$JAVA" ]]; then
  echo "MakepadActivity.java not found under $MAKEPAD_ROOT" >&2
  exit 1
fi

NEEDLE='    public void copyToClipboard(String content) {'
if ! grep -qF "$NEEDLE" "$JAVA"; then
  echo "copyToClipboard anchor missing in MakepadActivity.java" >&2
  exit 1
fi

# Add an import once (after the Activity import).
ensure_import() {
  local line="$1"
  if ! grep -qF "$line" "$JAVA"; then
    sed -i "s|import android.app.Activity;|import android.app.Activity;\n${line}|" "$JAVA"
  fi
}

# Insert snippet file $1 immediately before copyToClipboard.
insert_snippet() {
  local snippet="$1" tmp
  tmp="$(mktemp)"
  {
    # Everything before the needle
    awk -v needle="$NEEDLE" '
      index($0, needle) == 1 { exit }
      { print }
    ' "$JAVA"
    cat "$snippet"
    # Needle and the rest
    awk -v needle="$NEEDLE" '
      found || index($0, needle) == 1 { found = 1; print }
    ' "$JAVA"
  } > "$tmp"
  mv -f "$tmp" "$JAVA"
}

SHARE_MARK='    // Kumkaj: receipt share sheet'
share_block() {
  awk -v mark="$SHARE_MARK" -v needle="$NEEDLE" '
    index($0, mark) == 1 { on = 1 }
    on && index($0, needle) == 1 { exit }
    on { print }
  ' "$JAVA"
}
if grep -qF "$SHARE_MARK" "$JAVA" \
  && grep -q 'public void openUrl' "$JAVA" \
  && cmp -s <(share_block) "$ROOT/patches/makepad/MakepadActivity-share.java"; then
  echo "Android share/content/openUrl bridge already present (current)."
elif grep -q 'public void shareText' "$JAVA" && ! grep -qF "$SHARE_MARK" "$JAVA"; then
  echo "Android share bridge present without the Kumkaj marker — not replaced; check $JAVA" >&2
else
  if grep -qF "$SHARE_MARK" "$JAVA"; then
    tmp="$(mktemp)"
    awk -v mark="$SHARE_MARK" -v needle="$NEEDLE" '
      index($0, mark) == 1 { skip = 1 }
      skip && index($0, needle) == 1 { skip = 0 }
      !skip { print }
    ' "$JAVA" > "$tmp"
    mv -f "$tmp" "$JAVA"
    echo "Removed the older share/content bridge from $JAVA"
  fi
  ensure_import 'import android.content.Intent;'
  ensure_import 'import android.net.Uri;'
  ensure_import 'import java.io.ByteArrayOutputStream;'
  ensure_import 'import java.io.InputStream;'
  insert_snippet "$ROOT/patches/makepad/MakepadActivity-share.java"
  echo "Inserted shareText, openUrl and readContentUri into $JAVA"
fi

if grep -q 'public void keepScreenOn' "$JAVA"; then
  echo "Android keep-awake bridge already present."
else
  insert_snippet "$ROOT/patches/makepad/MakepadActivity-keep-awake.java"
  echo "Inserted keepScreenOn into $JAVA"
fi

if grep -q 'public boolean writeContentUri' "$JAVA"; then
  echo "Android write-to-picked-file bridge already present."
else
  insert_snippet "$ROOT/patches/makepad/MakepadActivity-write.java"
  echo "Inserted writeContentUri into $JAVA"
fi

if grep -q 'public void holdForBrowser' "$JAVA"; then
  echo "Android browser-hold bridge already present."
else
  insert_snippet "$ROOT/patches/makepad/MakepadActivity-browser-hold.java"
  echo "Inserted holdForBrowser into $JAVA"
fi

# App updates through Google Play (Play In-App Updates): the activity's
# kumkajAppUpdate (MakepadActivity-app-update.java) and Google's library.
# Before the print block: that one must stay last, right above the needle.
if grep -q 'public String kumkajAppUpdate' "$JAVA"; then
  echo "Android app-update bridge already present."
else
  insert_snippet "$ROOT/patches/makepad/MakepadActivity-app-update.java"
  echo "Inserted kumkajAppUpdate into $JAVA"
fi
# Google's Play In-App Updates library and what it needs, as plain jars
# (cargo-makepad has no Gradle): fetched once from Google's Maven at these
# exact versions, checked against the hashes below, and compiled into the
# app with the activity (compile.rs: every .jar in src/android/libs). The
# activity Play's sheet runs in (PlayCoreDialogWrapperActivity) and its
# theme are in the app's AndroidManifest.xml.template and res/values.
PLAY_LIBS="$MAKEPAD_ROOT/tools/cargo_makepad/src/android/libs"
PLAY_MAVEN="https://dl.google.com/dl/android/maven2"
PLAY_AARS=(
  "com/google/android/play/app-update/2.1.0/app-update-2.1.0.aar 1565e9ef014f7cb7193f0462e4d817480aff4b333fc7f7e0052bb932cc28820d"
  "com/google/android/play/core-common/2.0.3/core-common-2.0.3.aar 4303255f152c59b954919bb471d14ee5fed2df783565dea8528b08083ba7342b"
  "com/google/android/gms/play-services-tasks/18.0.2/play-services-tasks-18.0.2.aar 03465cf53680da23d3d4a3995c0329b7f73b211d38791ecb36e591febb896664"
  "com/google/android/gms/play-services-basement/18.1.0/play-services-basement-18.1.0.aar 03ba15f386cf260bde72fc4010fb89a820c47d51ce63bc09297eabe6cce09bdd"
)
# Not in the scratch runs that only rebuild the patched files.
if [[ -z "${KUMKAJ_BRIDGE_INNER:-}" && "${KUMKAJ_BRIDGE_NO_PATCH:-}" != "1" ]]; then
mkdir -p "$PLAY_LIBS"
for entry in "${PLAY_AARS[@]}"; do
  path="${entry% *}"
  sum="${entry#* }"
  name="$(basename "$path" .aar)"
  jar="$PLAY_LIBS/$name.jar"
  stamp="$PLAY_LIBS/$name.sha256"
  if [[ -f "$jar" && -f "$stamp" && "$(cat "$stamp")" == "$sum" ]]; then
    continue
  fi
  dl="$(mktemp -d)"
  if ! curl -fsSL --retry 3 -o "$dl/$name.aar" "$PLAY_MAVEN/$path"; then
    rm -rf "$dl"
    echo "error: could not download $name from Google's Maven ($PLAY_MAVEN/$path)." >&2
    exit 1
  fi
  got="$(sha256sum "$dl/$name.aar" | cut -d' ' -f1)"
  if [[ "$got" != "$sum" ]]; then
    rm -rf "$dl"
    echo "error: $name.aar has sha256 $got, expected $sum. Not used." >&2
    exit 1
  fi
  unzip -q -o "$dl/$name.aar" classes.jar -d "$dl"
  mv -f "$dl/classes.jar" "$jar"
  echo "$sum" > "$stamp"
  rm -rf "$dl"
  echo "Fetched $name.jar into ${PLAY_LIBS#"$MAKEPAD_ROOT"/}"
done
fi

PRINT_MARK='    // Kumkaj: PrintManager + Bluetooth SPP + USB host ESC/POS.'
# The block we inserted runs from the marker to the needle. It is current
# only when it equals the snippet; any other copy is replaced below. (The
# old test — "kumkajEscposPieceEnds is there" — kept the paced writes of an
# older snippet in every build after the snippet dropped them, 2026-11-15.)
print_block() {
  awk -v mark="$PRINT_MARK" -v needle="$NEEDLE" '
    $0 == mark { on = 1 }
    on && index($0, needle) == 1 { exit }
    on { print }
  ' "$JAVA"
}
if grep -qF "$PRINT_MARK" "$JAVA" \
  && cmp -s <(print_block) "$ROOT/patches/makepad/MakepadActivity-print.java"; then
  echo "Android print/Bluetooth/USB bridge already present (current)."
elif grep -q 'public boolean printDocument' "$JAVA" && ! grep -qF "$PRINT_MARK" "$JAVA"; then
  # printDocument without our marker: not ours to rewrite. Leave it.
  echo "Android print bridge present without the Kumkaj marker — not replaced; check $JAVA" >&2
else
  if grep -qF "$PRINT_MARK" "$JAVA"; then
    # An older snippet wrote each ticket in one burst (the head kept the
    # first few lines). It was inserted last, right before the needle: drop
    # it, then insert the current one below.
    tmp="$(mktemp)"
    awk -v mark="$PRINT_MARK" -v needle="$NEEDLE" '
      $0 == mark { skip = 1 }
      skip && index($0, needle) == 1 { skip = 0 }
      !skip { print }
    ' "$JAVA" > "$tmp"
    mv -f "$tmp" "$JAVA"
    echo "Removed the older print/Bluetooth/USB bridge from $JAVA"
  fi
  ensure_import 'import android.bluetooth.BluetoothAdapter;'
  ensure_import 'import android.bluetooth.BluetoothManager;'
  ensure_import 'import android.bluetooth.BluetoothDevice;'
  ensure_import 'import android.bluetooth.BluetoothSocket;'
  ensure_import 'import android.hardware.usb.UsbConstants;'
  ensure_import 'import android.hardware.usb.UsbDevice;'
  ensure_import 'import android.hardware.usb.UsbDeviceConnection;'
  ensure_import 'import android.hardware.usb.UsbEndpoint;'
  ensure_import 'import android.hardware.usb.UsbInterface;'
  ensure_import 'import android.hardware.usb.UsbManager;'
  ensure_import 'import android.print.PrintAttributes;'
  ensure_import 'import android.print.PrintDocumentAdapter;'
  ensure_import 'import android.print.PrintDocumentInfo;'
  ensure_import 'import android.print.PrintManager;'
  ensure_import 'import java.util.UUID;'
  insert_snippet "$ROOT/patches/makepad/MakepadActivity-print.java"
  echo "Inserted printDocument / Bluetooth / USB into $JAVA"
fi

JAVA_DIR="$(dirname "$JAVA")"
HELPER_DST="$JAVA_DIR/ImeInsetsAnimationHelper.java"
HELPER_SRC="$ROOT/patches/makepad/ImeInsetsAnimationHelper.java"
if [[ -f "$HELPER_SRC" ]]; then
  if [[ ! -f "$HELPER_DST" ]] || ! cmp -s "$HELPER_SRC" "$HELPER_DST"; then
    cp -f "$HELPER_SRC" "$HELPER_DST"
    echo "Installed ImeInsetsAnimationHelper.java into $JAVA_DIR"
  else
    echo "ImeInsetsAnimationHelper.java already current."
  fi
fi

COMPILE_RS="$MAKEPAD_ROOT/tools/cargo_makepad/src/android/compile.rs"

# Where an OS-document slip's pages go on the paper picked in the print
# dialog (printSlipPagesPlaced): plain arithmetic in its own class, so it
# also runs on a desktop JVM (patches/makepad/KumkajSlipLayoutTest.java).
LAYOUT_SRC="$ROOT/patches/makepad/KumkajSlipLayout.java"
LAYOUT_DST="$JAVA_DIR/KumkajSlipLayout.java"
if [[ ! -f "$LAYOUT_DST" ]] || ! cmp -s "$LAYOUT_SRC" "$LAYOUT_DST"; then
  cp -f "$LAYOUT_SRC" "$LAYOUT_DST"
  echo "Installed KumkajSlipLayout.java into $JAVA_DIR"
else
  echo "KumkajSlipLayout.java already current."
fi
if [[ -f "$COMPILE_RS" ]] && ! grep -qF 'KumkajSlipLayout.java' "$COMPILE_RS"; then
  perl -0pi -e 's/(        makepad_java_classes_dir\.join\("MakepadActivity\.java"\),\n)/$1        \/\/ OS-document page layout for the print dialog (plain arithmetic).\n        makepad_java_classes_dir.join("KumkajSlipLayout.java"),\n/' "$COMPILE_RS"
  if ! grep -qF 'KumkajSlipLayout.java' "$COMPILE_RS"; then
    echo "MakepadActivity.java compile.rs entry not found in $COMPILE_RS" >&2
    exit 1
  fi
  echo "Registered KumkajSlipLayout.java in $COMPILE_RS"
else
  echo "cargo-makepad already compiles KumkajSlipLayout.java."
fi

# Keeps the app from being frozen while a sign-in page is open in the
# browser (holdForBrowser): its job service, compiled with the activity and
# declared in the app's AndroidManifest.xml.template.
HOLD_SRC="$ROOT/patches/makepad/KumkajBrowserHoldJob.java"
HOLD_DST="$JAVA_DIR/KumkajBrowserHoldJob.java"
if [[ ! -f "$HOLD_DST" ]] || ! cmp -s "$HOLD_SRC" "$HOLD_DST"; then
  cp -f "$HOLD_SRC" "$HOLD_DST"
  echo "Installed KumkajBrowserHoldJob.java into $JAVA_DIR"
else
  echo "KumkajBrowserHoldJob.java already current."
fi
if [[ -f "$COMPILE_RS" ]] && ! grep -qF 'KumkajBrowserHoldJob.java' "$COMPILE_RS"; then
  perl -0pi -e 's/(        makepad_java_classes_dir\.join\("MakepadActivity\.java"\),\n)/$1        \/\/ Keeps the app unfrozen while a sign-in page is open in the browser.\n        makepad_java_classes_dir.join("KumkajBrowserHoldJob.java"),\n/' "$COMPILE_RS"
  if ! grep -qF 'KumkajBrowserHoldJob.java' "$COMPILE_RS"; then
    echo "MakepadActivity.java compile.rs entry not found in $COMPILE_RS" >&2
    exit 1
  fi
  echo "Registered KumkajBrowserHoldJob.java in $COMPILE_RS"
else
  echo "cargo-makepad already compiles KumkajBrowserHoldJob.java."
fi

# Soft-keyboard height on API 26–29. Under adjustNothing WindowManager never
# folds the IME into this window's visible frame (vf = cf), so
# MakepadImeInsets measured 0 and native code never got DidShow. Measured on
# Huawei AGS2-W09 / API 26 / SwiftKey. MakepadImeProbe.java reads the real
# keyboard top from an adjustResize side panel; MakepadImeInsets uses that
# overlap when Type.ime() is unavailable. API 30+ never creates the probe.
PROBE_SRC="$ROOT/patches/makepad/MakepadImeProbe.java"
PROBE_DST="$JAVA_DIR/MakepadImeProbe.java"
if [[ ! -f "$PROBE_DST" ]] || ! cmp -s "$PROBE_SRC" "$PROBE_DST"; then
  cp -f "$PROBE_SRC" "$PROBE_DST"
  echo "Installed MakepadImeProbe.java into $JAVA_DIR"
else
  echo "MakepadImeProbe.java already current."
fi

# --- Kumkaj bridge of Makepad PR #1432 ("Compiling shaders" cover) ---
# DROP this whole block when MAKEPAD_REV / makepad-full already ships #1432
# (showShaderCompileScreen + PIPELINE_CACHE_COLD). See docs/DEV.md § Android
# first-launch shader compile.
SHADER_SCREEN_JAVA="$ROOT/patches/makepad/MakepadShaderCompileScreen.java"
SHADER_SCREEN_DST="$MAKEPAD_ROOT/tools/cargo_makepad/src/android/java/dev/makepad/android/MakepadShaderCompileScreen.java"
if [[ -f "$SHADER_SCREEN_JAVA" ]]; then
  cp "$SHADER_SCREEN_JAVA" "$SHADER_SCREEN_DST"
fi
RES_VALUES="$MAKEPAD_ROOT/tools/cargo_makepad/src/android/res/values"
mkdir -p "$RES_VALUES"
for xml in makepad_shader_compile_colors.xml makepad_shader_compile_strings.xml; do
  if [[ -f "$ROOT/patches/makepad/$xml" ]]; then
    cp "$ROOT/patches/makepad/$xml" "$RES_VALUES/$xml"
  fi
done
COMPILE_RS="$MAKEPAD_ROOT/tools/cargo_makepad/src/android/compile.rs"
if [[ -f "$COMPILE_RS" ]] && ! grep -qF 'MakepadShaderCompileScreen.java' "$COMPILE_RS"; then
  sed -i 's|makepad_java_classes_dir.join("MakepadActivity.java"),|makepad_java_classes_dir.join("MakepadActivity.java"),\n        // First-launch "Compiling shaders" cover (Kumkaj bridge of Makepad PR #1432).\n        makepad_java_classes_dir.join("MakepadShaderCompileScreen.java"),|' "$COMPILE_RS"
  echo "Registered MakepadShaderCompileScreen.java in compile.rs"
fi

# --- The rest of Kumkaj's edits to cargo-makepad: one patch -----------------
# MakepadActivity.java and cargo-makepad's compile.rs also carry edits that are
# not snippets: the IME re-tap and API-26 guards, the clipboard-bar fixes, the
# runtime drawable lookup, the IME inset height work and its probe wiring, the
# Android asset pruning and menu-asset packaging, the "Compiling shaders"
# cover (Makepad PR #1432) and the registrations of the classes above in
# compile.rs. They live in patches/makepad/android-activity-bridge.patch — a
# plain unified diff against what the steps above leave (regenerate it with
# scripts/make-android-bridge-patch.sh after changing either side).
# Idempotent: already applied → nothing to do.
if [[ "${KUMKAJ_BRIDGE_NO_PATCH:-}" == "1" ]]; then
  # scripts/make-android-bridge-patch.sh: stop after the steps above.
  exit 0
fi
BRIDGE_PATCH="$ROOT/patches/makepad/android-activity-bridge.patch"
CM_TOOL="$MAKEPAD_ROOT/tools/cargo_makepad"
if [[ ! -f "$BRIDGE_PATCH" ]]; then
  echo "error: $BRIDGE_PATCH missing" >&2
  exit 1
fi
if patch -p1 -d "$MAKEPAD_ROOT" -R --dry-run -s -f < "$BRIDGE_PATCH" >/dev/null 2>&1; then
  echo "Android activity bridge patch already applied."
elif patch -p1 -d "$MAKEPAD_ROOT" --dry-run -s -f < "$BRIDGE_PATCH" >/dev/null 2>&1; then
  patch -p1 -d "$MAKEPAD_ROOT" -s -f < "$BRIDGE_PATCH"
  echo "Applied patches/makepad/android-activity-bridge.patch to $CM_TOOL"
else
  echo "error: android-activity-bridge.patch neither applies nor is already applied in $MAKEPAD_ROOT." >&2
  echo "  The tree was edited by hand or by an older version of this script. Reset these files and run again:" >&2
  echo "  git -C $MAKEPAD_ROOT checkout -- ${BRIDGE_FILES[*]}" >&2
  exit 1
fi
