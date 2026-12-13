#!/usr/bin/env bash
# Hard rule: Khaynjo ships the full language catalogue, and its website uses that
# same set (docs/WEBSITES.md; .cursor/rules/languages-countries-floor.mdc).
#
#   ./scripts/check-language-parity.sh
#
# Checks apps/khaynjo and sites/khaynjo:
#   - LANGUAGES in apps/khaynjo/src/locale.rs holds every language of the catalogue
#     floor (scripts/language-floor.txt)
#   - Core WorldFonts Regular Noto faces under resources/fonts/
#   - the site's catalogue, language picker and translation tables match the app's
#
# One product per repository since 2026-12-13. The old shared workspace kept the
# four apps equal by comparing them with each other ("no app may miss a language
# another app has"). That comparison cannot run inside one repository, so every
# repository holds the same floor list instead: languages may be added, none of
# the listed ones may be dropped.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
APPS=(khaynjo)
REF=khaynjo

extract_codes() {
  local locale="$1"
  gawk '
    /pub const LANGUAGES/ { in_l = 1 }
    in_l && match($0, /code:[[:space:]]*"([^"]+)"/, m) { print m[1] }
    in_l && /^];/ { in_l = 0 }
  ' "$locale"
}

tsv_stems() {
  local dir="$1"
  find "$dir" -maxdepth 1 -name '*.tsv' -printf '%f\n' | sed 's/\.tsv$//' | sort
}

ref_codes="$(extract_codes "$ROOT/apps/$REF/src/locale.rs")"
ref_tsv="$(tsv_stems "$ROOT/apps/$REF/translations")"
ref_n="$(printf '%s\n' "$ref_codes" | grep -c . || true)"

if [[ "$ref_n" -lt 100 ]]; then
  echo "error: $REF LANGUAGES only has $ref_n codes — parse failed?" >&2
  exit 1
fi

# The catalogue floor: every language listed there must be in LANGUAGES.
FLOOR_FILE="$ROOT/scripts/language-floor.txt"
floor_codes="$(grep -vE '^[[:space:]]*(#|$)' "$FLOOR_FILE" | LC_ALL=C sort)"
floor_n="$(printf '%s\n' "$floor_codes" | grep -c . || true)"
if [[ "$floor_n" -lt 115 ]]; then
  echo "error: scripts/language-floor.txt lists $floor_n languages — the floor is 115+ (.cursor/rules/languages-countries-floor.mdc)" >&2
  exit 1
fi
missing="$(LC_ALL=C comm -23 <(printf '%s\n' "$floor_codes") <(printf '%s\n' "$ref_codes" | LC_ALL=C sort))"
if [[ -n "$missing" ]]; then
  echo "error: apps/$REF/src/locale.rs LANGUAGES is below the catalogue floor — missing: $(printf '%s ' $missing)" >&2
  exit 1
fi

fail=0

# Core script faces every app WorldFonts must keep (names relative to resources/fonts).
CORE_FONTS=(
  NotoSans-Regular.ttf
  NotoSansDevanagari-Regular.ttf
  NotoSansBengali-Regular.ttf
  NotoSansTamil-Regular.ttf
  NotoSansTelugu-Regular.ttf
  NotoSansGujarati-Regular.ttf
  NotoSansKannada-Regular.ttf
  NotoSansMalayalam-Regular.ttf
  NotoSansGurmukhi-Regular.ttf
  NotoSansOriya-Regular.ttf
  NotoSansArabic-Regular.ttf
  NotoSansHebrew-Regular.ttf
  NotoSansThai-Regular.ttf
  NotoSansSinhala-Regular.ttf
  NotoSansMyanmar-Regular.ttf
  NotoSansKhmer-Regular.ttf
  NotoSansLao-Regular.ttf
  NotoSansTibetan-Regular.ttf
  NotoSansEthiopic-Regular.ttf
  NotoSansThaana-Regular.ttf
  NotoSansGeorgian-Regular.ttf
  NotoSansArmenian-Regular.ttf
  NotoSansMeeteiMayek-Regular.ttf
  NotoSansOlChiki-Regular.ttf
  fa-solid-900.ttf
  # What a bill / KOT prints Chinese, Japanese and Korean with (receipt_raster.rs
  # include_bytes!); cut by scripts/site-cjk-font.sh apps/<app>.
  AppCJK-SC.otf
  AppCJK-TC.otf
  AppCJK-JP.otf
  AppCJK-KR.otf
)

for app in "${APPS[@]}"; do
  for f in "${CORE_FONTS[@]}"; do
    if [[ ! -s "$ROOT/apps/$app/resources/fonts/$f" ]]; then
      echo "error: apps/$app/resources/fonts/$f missing (WorldFonts / language scripts)" >&2
      fail=1
    fi
  done
done

if [[ "$fail" -ne 0 ]]; then
  echo "language check FAILED — apps/$REF must ship the full catalogue and its core fonts" >&2
  exit 1
fi

# Websites translate their own copy into the same catalogue (site i18n):
# sites/_shared/i18n/languages.rs and lang-nav.js LANGS = the apps' LANGUAGES,
# every site's static/js carries the shared lang-nav.js / site-i18n.js, and
# every site ships the apps' set of translation tables.
SITES=(khaynjo)
site_codes="$(extract_codes "$ROOT/sites/_shared/i18n/languages.rs")"
if [[ "$site_codes" != "$ref_codes" ]]; then
  echo "error: sites/_shared/i18n/languages.rs differs from apps/$REF LANGUAGES — run ./scripts/sync-site-i18n.sh" >&2
  fail=1
fi
nav_codes="$(gawk '/var LANGS = \[/ { s = $0; while (match(s, /"code": "([^"]+)"/, m)) { print m[1]; s = substr(s, RSTART + RLENGTH) } }' "$ROOT/sites/_shared/chrome/lang-nav.js")"
if [[ "$nav_codes" != "$ref_codes" ]]; then
  echo "error: sites/_shared/chrome/lang-nav.js LANGS differs from apps/$REF LANGUAGES (codes or order)" >&2
  fail=1
fi
for site in "${SITES[@]}"; do
  for js in lang-nav.js site-i18n.js; do
    if ! cmp -s "$ROOT/sites/_shared/chrome/$js" "$ROOT/sites/$site/static/js/$js"; then
      echo "error: sites/$site/static/js/$js is not the shared copy — run ./scripts/sync-site-i18n.sh" >&2
      fail=1
    fi
  done
  if [[ ! -f "$ROOT/sites/$site/src/locale.rs" ]]; then
    echo "error: sites/$site/src/locale.rs missing (site language support)" >&2
    fail=1
  fi
  tsv="$(tsv_stems "$ROOT/sites/$site/translations" 2>/dev/null || true)"
  if [[ "$tsv" != "$ref_tsv" ]]; then
    echo "error: sites/$site/translations set differs from apps/$REF — run ./scripts/scaffold-site-translations.sh $site" >&2
    fail=1
  fi
done

if [[ "$fail" -ne 0 ]]; then
  echo "language parity FAILED after the site checks" >&2
  exit 1
fi

echo "language check OK: apps/$REF has $ref_n LANGUAGES codes (floor: $floor_n), $(printf '%s\n' "$ref_tsv" | grep -c .) translation tables, core WorldFonts present; sites/$REF is on the same catalogue and tables"
