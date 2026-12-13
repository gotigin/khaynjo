#!/usr/bin/env bash
# Cut the CJK faces a Kumkaj site needs for its own language packs.
#
#   ./scripts/site-cjk-font.sh <site>      # khaynjo | moklanjo | kirano | tabiyat | kumkaj
#   ./scripts/site-cjk-font.sh apps/<app>  # AppCJK-{SC,TC,JP,KR}.otf for a native app (see below)
#
# Writes sites/<site>/resources/fonts/SiteCJK-{SC,TC,JP,KR}.otf: Noto Sans CJK
# Regular (OFL) cut to the characters of translations/zh.tsv, zh-Hant.tsv,
# ja.tsv and ko.tsv — one face per language so Han characters take their own
# regional shapes. Each is a few hundred KB and loads only when a visitor picks
# that language (font_cjk_* in ui.rs). `every_translation_draws_with_the_site_fonts`
# fails when a pack gains a character its face lacks — rerun this script then.
# Needs curl and cargo (tools/font-tools).
#
# Source: the official notofonts/noto-cjk release Sans2.004 (pinned URL, checked
# against its SHA-256), downloaded once into ~/.cache/kumkaj-fonts. Never a copy
# from the machine's own font folders (docs/FONTS.md). NOTO_CJK_TTC=<file> uses a
# local copy of that same release instead.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SITE="${1:?usage: site-cjk-font.sh <site> | apps/<app>}"
# A site gets SiteCJK-*.otf; a native app (apps/khaynjo) gets AppCJK-*.otf —
# small cuts instead of the 19 MB LXGW face the app dropped for Android
# start-up time (apps/khaynjo/src/ui_script.rs, WorldFonts).
case "$SITE" in
  apps/*) DIR="$ROOT/$SITE"; PREFIX=AppCJK ;;
  *) DIR="$ROOT/sites/$SITE"; PREFIX=SiteCJK ;;
esac
CJK_URL="https://raw.githubusercontent.com/notofonts/noto-cjk/Sans2.004/Sans/OTC/NotoSansCJK-Regular.ttc"
CJK_SHA256="b76b0433203017ca80401b2ee0dd69350349871c4b19d504c34dbdd80541690a"
[[ -d "$DIR/translations" ]] || { echo "error: no $DIR/translations" >&2; exit 1; }
cargo build -q --release --manifest-path "$ROOT/Cargo.toml" -p font-tools
FONT_TOOLS="$ROOT/target/release/font-tools"
if [[ -n "${NOTO_CJK_TTC:-}" ]]; then
  TTC="$NOTO_CJK_TTC"
else
  CACHE="${XDG_CACHE_HOME:-$HOME/.cache}/kumkaj-fonts"
  TTC="$CACHE/NotoSansCJK-Regular-Sans2.004.ttc"
  if [[ ! -f "$TTC" ]]; then
    mkdir -p "$CACHE"
    echo "Downloading Noto Sans CJK (Sans2.004, ~19 MB) from notofonts/noto-cjk…"
    curl -fL --retry 2 -o "$TTC.part" "$CJK_URL"
    mv "$TTC.part" "$TTC"
  fi
fi
[[ -f "$TTC" ]] || { echo "error: missing $TTC" >&2; exit 1; }
echo "$CJK_SHA256  $TTC" | sha256sum -c --quiet - \
  || { echo "error: $TTC is not the pinned Noto Sans CJK Sans2.004 release" >&2; exit 1; }
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
# face index in the collection: 0 JP, 1 KR, 2 SC, 3 TC
#
# common_chars TAG — the everyday characters of one CJK face, from the national
# legacy standards (iconv decodes the code tables):
#   SC  GB 2312 level 1 (3755 hanzi) and its symbol rows
#   TC  Big5 level 1 (5401 hanzi) and its symbol rows
#   JP  JIS X 0208 level 1 kanji (about 2965), kana and symbols
#   KR  KS X 1001 Hangul (2350 syllables), jamo and symbols
# An app draws and prints what the owner types (a menu in Chinese, Japanese or
# Korean), so its cut holds these on top of the language pack's own words.
common_chars() {
  local codec hi_rows lo_ranges hi lo hx lx
  case "$1" in
    SC) codec=GB2312; hi_rows="$(seq 161 168) $(seq 176 215)"; lo_ranges="161-254" ;;
    TC) codec=CP950; hi_rows="$(seq 161 163) $(seq 164 198)"; lo_ranges="64-126 161-254" ;;
    JP) codec=SHIFT_JIS; hi_rows="$(seq 129 132) $(seq 136 159)"; lo_ranges="64-126 128-252" ;;
    KR) codec=EUC-KR; hi_rows="$(seq 161 174) $(seq 176 200)"; lo_ranges="161-254" ;;
    *) echo "common_chars: tag must be SC, TC, JP or KR" >&2; return 2 ;;
  esac
  for hi in $hi_rows; do
    printf -v hx '%02x' "$hi"
    for range in $lo_ranges; do
      for ((lo = ${range%-*}; lo <= ${range#*-}; lo++)); do
        printf -v lx '%02x' "$lo"
        # shellcheck disable=SC2059
        printf "\\x${hx}\\x${lx}\\n"
      done
    done
  done | { iconv -f "$codec" -t UTF-8 -c 2>/dev/null || true; } | tr -d '\n'
}

# cut_face PREFIX TAG CODE INDEX [common]: one face. "common" adds the everyday
# characters of the face (PrintCJK, apps only — see below).
cut_face() {
  local prefix="$1" tag="$2" code="$3" index="$4" common="${5:-}"
  local pack="$DIR/translations/$code.tsv"
  {
    [[ -f "$pack" ]] && cut -f2- "$pack"
    # The picker shows each language by its own name (an app's LANGUAGES in
    # src/locale.rs): that name needs its glyphs too (yue draws in the TC face).
    for lang in $code $([[ $code == zh-Hant ]] && echo yue); do
      # An app lists its languages in src/locale.rs, the sites in _shared.
      for src in "$DIR/src/locale.rs" "$ROOT/sites/_shared/i18n/languages.rs"; do
        [[ -f "$src" ]] && { grep -h "code: \"$lang\"" "$src" | sed -n 's/.*native_name: "\([^"]*\)".*/\1/p' || true; }
      done
    done
    [[ -n "$common" ]] && common_chars "$tag"
    # Punctuation and digits the copy may use in full width.
    printf '，。、；：？！「」『』（）《》〈〉【】・…—～％０１２３４５６７８９'
  } | LC_ALL=C.UTF-8 grep -o . | LC_ALL=C.UTF-8 sort -u | tr -d '\n' > "$WORK/$prefix$tag.txt"
  local out="$DIR/resources/fonts/$prefix-$tag.otf" extra=()
  # Screen text is rasterised from outlines by Makepad and printed pictures by
  # receipt_raster: hints are dead weight in an app's face.
  [[ -n "$common" ]] && extra=(--no-hinting)
  "$FONT_TOOLS" subset "$TTC" --font-number="$index" --text-file="$WORK/$prefix$tag.txt" \
    --layout-features='*' --notdef-outline "${extra[@]}" --output-file="$out"
  echo "$prefix-$tag.otf ($code): $(LC_ALL=C.UTF-8 wc -m < "$WORK/$prefix$tag.txt") characters, $(( $(stat -c %s "$out") / 1024 )) KB"
}
for spec in "zh:SC:2" "zh-Hant:TC:3" "ja:JP:0" "ko:KR:1"; do
  IFS=: read -r code tag index <<<"$spec"
  # An app draws AND PRINTS what the owner types (a menu in Chinese, Japanese
  # or Korean), so its cut holds the everyday characters of the face on top of
  # the packs' words; a site only needs its own words.
  if [[ "$PREFIX" == AppCJK ]]; then cut_face "$PREFIX" "$tag" "$code" "$index" common
  else cut_face "$PREFIX" "$tag" "$code" "$index"; fi
done
