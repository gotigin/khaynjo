#!/usr/bin/env bash
# Install Khaynjo for the current user (Linux).
#
# From the repo (preferred entry points — no flags to remember):
#   ./apps/khaynjo/scripts/install-linux.sh       → rebuild prod package, install
#   ./apps/khaynjo/scripts/install-linux-dev.sh   → rebuild dev package, install
#
# From a staged package folder (dist/…/install.sh copy): installs that folder.
# Optional: install-linux.sh /path/to/package
#
# Package layout:
#   bin/kumkaj-khaynjo
#   kumkaj_khaynjo/resources/   (fonts + icons; underscores = Makepad crate name)
#   install-manifest.env
#   uninstall.sh
#   desktop-ids.sh
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
MODE=""
PKG=""
for arg in "$@"; do
  case "$arg" in
    # Kept for install-linux-dev.sh / uninstall wrappers — not the user-facing API.
    --dev|--debug|--development) MODE=development ;;
    --prod|--production) MODE=production ;;
    *)
      if [[ -n "$PKG" ]]; then
        echo "Unexpected argument: $arg" >&2
        exit 1
      fi
      PKG="$arg"
      ;;
  esac
done

# Always rebuild from the repo so a leftover dist/ cannot install yesterday's binary.
# Staged package copies (install.sh next to install-manifest.env) skip this.
if [[ -z "$PKG" && -f "$SCRIPT_DIR/install-manifest.env" ]]; then
  PKG="$SCRIPT_DIR"
elif [[ -z "$PKG" && "$MODE" == "development" && -f "$SCRIPT_DIR/package-linux-dev.sh" ]]; then
  echo "Building the development package, then installing it."
  "$SCRIPT_DIR/package-linux-dev.sh"
  DEV_PKG="$SCRIPT_DIR/../../../dist/khaynjo-linux-dev"
  if [[ ! -f "$DEV_PKG/install-manifest.env" ]]; then
    echo "No development package at dist/khaynjo-linux-dev/" >&2
    exit 1
  fi
  PKG="$(cd "$DEV_PKG" && pwd)"
elif [[ -z "$PKG" && -f "$SCRIPT_DIR/package-linux.sh" ]]; then
  echo "Building the production package, then installing it."
  "$SCRIPT_DIR/package-linux.sh"
  PROD_PKG="$SCRIPT_DIR/../../../dist/khaynjo-linux"
  if [[ ! -f "$PROD_PKG/install-manifest.env" ]]; then
    echo "No production package at dist/khaynjo-linux/" >&2
    exit 1
  fi
  PKG="$(cd "$PROD_PKG" && pwd)"
elif [[ -z "$PKG" ]]; then
  PKG="$SCRIPT_DIR"
fi
PKG="$(cd "$PKG" && pwd)"

IDS="$PKG/desktop-ids.sh"
[[ -f "$IDS" ]] || IDS="$SCRIPT_DIR/desktop-ids.sh"
# shellcheck source=desktop-ids.sh
source "$IDS"

MANIFEST="$PKG/install-manifest.env"
if [[ ! -f "$MANIFEST" ]]; then
  echo "Missing install-manifest.env in $PKG" >&2
  echo "From the repo use ./apps/khaynjo/scripts/install-linux.sh or install-linux-dev.sh." >&2
  exit 1
fi
desktop_load_manifest "$MANIFEST"

BIN_SRC=""
for cand in "$PKG/bin/kumkaj-khaynjo" "$PKG/kumkaj-khaynjo"; do
  if [[ -f "$cand" ]]; then
    BIN_SRC="$cand"
    break
  fi
done
if [[ -z "$BIN_SRC" ]]; then
  echo "Missing binary: $PKG/bin/kumkaj-khaynjo" >&2
  exit 1
fi
RES_DIR="kumkaj_khaynjo"
if [[ ! -d "$PKG/$RES_DIR/resources" ]]; then
  if [[ -d "$PKG/kumkaj-khaynjo/resources" ]]; then
    echo "Found legacy hyphenated resources at $PKG/kumkaj-khaynjo/resources" >&2
    echo "Makepad needs kumkaj_khaynjo/resources (underscores). Re-run the package script." >&2
    exit 1
  fi
  echo "Missing resources: $PKG/$RES_DIR/resources" >&2
  echo "Re-run the package script so fonts/icons ship beside the binary." >&2
  exit 1
fi
if [[ ! -f "$PKG/$RES_DIR/resources/fonts/NotoSans-Regular.ttf" ]]; then
  echo "Missing UI font: $PKG/$RES_DIR/resources/fonts/NotoSans-Regular.ttf" >&2
  echo "Run ./scripts/fetch-ui-fonts.sh apps/khaynjo then re-package." >&2
  exit 1
fi
if [[ ! -f "$PKG/$RES_DIR/resources/fonts/fa-solid-900.ttf" ]]; then
  echo "Missing icon font: $PKG/$RES_DIR/resources/fonts/fa-solid-900.ttf" >&2
  echo "Floor/header icon buttons will be empty boxes without it." >&2
  echo "Run ./scripts/fetch-ui-fonts.sh apps/khaynjo then re-package." >&2
  exit 1
fi

# Copy folder $1 over $2 (rsync when there is one: many desktops lack it,
# and the in-app update runs this script on the shop's own computer).
copy_tree() {
  if command -v rsync >/dev/null 2>&1; then
    rsync -a --delete "$1/" "$2/"
  else
    rm -rf "$2"
    mkdir -p "$2"
    cp -a "$1/." "$2/"
  fi
}

INSTALL_DIR="$(desktop_install_dir_linux)"
BIN_DIR="$(desktop_bin_dir_linux)"
APP_DIR="$(desktop_applications_dir_linux)"
BIN_NAME="$(desktop_bin_name)"
ENTRY_ID="$(desktop_entry_id)"
DATA_DIR="$(desktop_data_dir_linux)"
LABEL="${KUMKAJ_APP_LABEL}"
SLUG="$(desktop_install_slug)"

echo "Installing $LABEL"
echo "  App files:    $INSTALL_DIR"
echo "  Command:      $BIN_DIR/$BIN_NAME"
echo "  Data (later): $DATA_DIR"
echo "  App id:       $KUMKAJ_APP_ID"

rm -rf "$INSTALL_DIR"
mkdir -p "$INSTALL_DIR/bin" "$BIN_DIR" "$APP_DIR"

cp -f "$BIN_SRC" "$INSTALL_DIR/bin/kumkaj-khaynjo"
chmod +x "$INSTALL_DIR/bin/kumkaj-khaynjo"
# Makepad layout: resources at <install>/kumkaj_khaynjo/resources next to run cwd.
mkdir -p "$INSTALL_DIR/$RES_DIR"
copy_tree "$PKG/$RES_DIR/resources" "$INSTALL_DIR/$RES_DIR/resources"
# Menu shelf + client templates (package root; exe under bin/ → lookup goes up).
if [[ -d "$PKG/assets" ]]; then
  copy_tree "$PKG/assets" "$INSTALL_DIR/assets"
fi
# Drop any leftover hyphenated tree from older installs.
rm -rf "$INSTALL_DIR/kumkaj-khaynjo"

cat >"$INSTALL_DIR/run.sh" <<EOF
#!/usr/bin/env bash
set -euo pipefail
ROOT="\$(cd "\$(dirname "\${BASH_SOURCE[0]}")" && pwd)"
export MAKEPAD_PACKAGE_DIR=.
cd "\$ROOT"
exec "\$ROOT/bin/kumkaj-khaynjo" "\$@"
EOF
chmod +x "$INSTALL_DIR/run.sh"

cat >"$BIN_DIR/$BIN_NAME" <<EOF
#!/usr/bin/env bash
exec "$INSTALL_DIR/run.sh" "\$@"
EOF
chmod +x "$BIN_DIR/$BIN_NAME"

UNINSTALL_SRC="$PKG/uninstall.sh"
[[ -f "$UNINSTALL_SRC" ]] || UNINSTALL_SRC="$SCRIPT_DIR/uninstall-linux.sh"
cp -f "$UNINSTALL_SRC" "$INSTALL_DIR/uninstall.sh"
chmod +x "$INSTALL_DIR/uninstall.sh"
cp -f "$IDS" "$INSTALL_DIR/desktop-ids.sh"

desktop_write_manifest "$INSTALL_DIR/install-manifest.env"
mkdir -p "${XDG_CONFIG_HOME:-$HOME/.config}/kumkaj"
desktop_write_manifest "${XDG_CONFIG_HOME:-$HOME/.config}/kumkaj/${SLUG}.env"

ICON="$INSTALL_DIR/$RES_DIR/resources/icon_256.png"
[[ -f "$ICON" ]] || ICON="$INSTALL_DIR/$RES_DIR/resources/icon_128.png"

cat >"$APP_DIR/${ENTRY_ID}.desktop" <<EOF
[Desktop Entry]
Type=Application
Version=1.0
Name=$LABEL
Comment=Restaurant orders, kitchen and books
Exec=$INSTALL_DIR/run.sh
Icon=$ICON
Terminal=false
Categories=Office;Finance;
StartupWMClass=kumkaj-khaynjo
EOF

cat >"$APP_DIR/${ENTRY_ID}-uninstall.desktop" <<EOF
[Desktop Entry]
Type=Application
Version=1.0
Name=Uninstall $LABEL
Comment=Remove $LABEL (asks which local data to keep)
Exec=$INSTALL_DIR/uninstall.sh
Terminal=true
Categories=Utility;
EOF

if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$APP_DIR" 2>/dev/null || true
fi

echo
echo "Installed $LABEL."
echo "  Start:  $BIN_NAME   or app menu \"$LABEL\""
echo "  Remove: app menu \"Uninstall $LABEL\"  or  $INSTALL_DIR/uninstall.sh"
echo "  Data:   $DATA_DIR  (created on first run; uninstall asks keep vs delete)"
