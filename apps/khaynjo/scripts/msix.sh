#!/usr/bin/env bash
# Khaynjo MSIX (Microsoft Store / sideload): dist/Khaynjo-<ver>.msix
# Identity Name is stable — never change after Store publish.
#   apps/khaynjo/scripts/msix.sh        # prod
#   apps/khaynjo/scripts/msix.sh dev    # dev
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/../../.." && pwd)"
export KUMKAJ_APP_DIR="$ROOT/apps/khaynjo"
export KUMKAJ_BIN_NAME=kumkaj-khaynjo
# Store settings, each from Partner Center → the app → Product Identity. The
# defaults are the published app; set the variables to build for another
# Partner Center app or account (apps/khaynjo/docs/PUBLISH_WINDOWS_STORE.md,
# "Another Store app or account"):
#   KUMKAJ_MSIX_NAME              name people see: Start menu, tile, splash,
#                                 "Start with this computer" (keep it Khaynjo)
#   KUMKAJ_MSIX_STORE_NAME        Properties/DisplayName = the reserved Store
#                                 name, if it is not KUMKAJ_MSIX_NAME
#   KUMKAJ_MSIX_IDENTITY          Package/Identity/Name (never rename after publish)
#   KUMKAJ_MSIX_PUBLISHER         Package/Identity/Publisher, "CN=…"
#   KUMKAJ_MSIX_PUBLISHER_DISPLAY Package/Properties/PublisherDisplayName
#   KUMKAJ_MSIX_VERSION           a.b.c (or a.b.c.0); default: Cargo version
export KUMKAJ_MSIX_NAME="${KUMKAJ_MSIX_NAME:-Khaynjo}"
export KUMKAJ_MSIX_IDENTITY="${KUMKAJ_MSIX_IDENTITY:-MearajBhagad.Khaynjo}"
export KUMKAJ_MSI_PKG_PROD="$ROOT/dist/khaynjo-windows"
export KUMKAJ_MSI_PKG_DEV="$ROOT/dist/khaynjo-windows-dev"
export KUMKAJ_MSI_PACKAGE_PROD="$HERE/windows-prod.sh"
export KUMKAJ_MSI_PACKAGE_DEV="$HERE/windows-dev.sh"
exec "$ROOT/scripts/build-msix.sh" "${1:-prod}"
