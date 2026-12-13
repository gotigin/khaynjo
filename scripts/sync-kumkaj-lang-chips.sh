#!/usr/bin/env bash
# Regenerate kumkaj.com §06 WordChips from apps/khaynjo LANGUAGES.
# Run after changing the catalogue. check-language-parity.sh enforces app equality.
# Bash + awk + sed only.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
LOCALE="$ROOT/apps/khaynjo/src/locale.rs"
UI="$ROOT/sites/kumkaj/src/ui.rs"
INDENT='                                '

# "code<TAB>native name" for every LANGUAGES row.
rows="$(awk '/^pub const LANGUAGES/ { on = 1 } on && /^\];/ { exit } on' "$LOCALE" \
  | sed -n 's/.*code: *"\([^"]*\)" *, *name_en: *"[^"]*" *, *native_name: *"\([^"]*\)".*/\1\t\2/p')"
count="$(printf '%s\n' "$rows" | grep -c .)"
if [[ "$count" -lt 100 ]]; then
  echo "expected ~115 languages, got $count" >&2
  exit 1
fi

declare -A FOOD=(
  [en]="Food ready"
  [hi]="खाना तैयार"
  [gu]="જમવાનું તૈયાર"
  [ta]="உணவு தயார்"
  [bn]="খাবার তৈরি"
  [ur]="کھانا تیار"
)
esc() { local s="${1//\\/\\\\}"; printf '%s' "${s//\"/\\\"}"; }

BLOCK="$(mktemp)"
trap 'rm -f "$BLOCK" "$BLOCK.new"' EXIT
while IFS=$'\t' read -r code native; do
  word="${FOOD[$code]:-$native}"
  printf '%sWordChip{lang.body: "%s" word.body: "%s"}\n' "$INDENT" "$(esc "$native")" "$(esc "$word")"
done <<< "$rows" > "$BLOCK"

if ! grep -qF '// BEGIN CATALOGUE_LANG_CHIPS' "$UI" || ! grep -qF '// END CATALOGUE_LANG_CHIPS' "$UI"; then
  echo "markers missing in sites/kumkaj/src/ui.rs — run once by hand" >&2
  exit 1
fi
awk -v block="$BLOCK" '
  /\/\/ BEGIN CATALOGUE_LANG_CHIPS/ { print; while ((getline line < block) > 0) print line; skip = 1; next }
  /\/\/ END CATALOGUE_LANG_CHIPS/ { skip = 0 }
  !skip { print }
' "$UI" > "$BLOCK.new"
mv -f "$BLOCK.new" "$UI"
echo "synced $count WordChips into sites/kumkaj/src/ui.rs"
