#!/usr/bin/env bash
# Shrink the fonts in a staged khaynjo.com tree to the characters the site draws.
#
# Every font a Makepad site declares is fetched before its first frame, and
# the files are whole typefaces: 22 files, 3.8 MB. This rewrites the
# staged copies — never the ones in the repo — so each keeps only
#   - every character that appears in sites/khaynjo/src/*.rs (all the site's copy,
#     tables and symbols live there), and
#   - plain Latin for anything typed or computed: Basic Latin everywhere, and
#     in the Latin faces also Latin-1, Latin Extended-A, general punctuation,
#     currency signs and the four arrows.
# Shaping tables are kept for the glyphs that stay, so conjuncts and joined
# forms still work. Names are replaced with placeholders (some of these
# faces reserve their name for the unmodified font).
#
# Variable display faces are pinned to the weight `ui.rs` draws (Baloo 2
# wght=720) before subsetting, so the staged file drops unused masters.
#
#   ./sites/khaynjo/scripts/subset-fonts.sh <staged public dir>
#
# Needs cargo: the cutting is tools/font-tools, built on first use.
# Text a visitor types in a script the site's own copy does not use shows empty boxes — add a sample
# of it to the sources if that ever matters.
# Used by preview-web.sh and deploy-firebase.sh.
set -euo pipefail

OUT="${1:?usage: subset-fonts.sh <staged public dir>}"
SITE="$(cd "$(dirname "$0")/.." && pwd)"
FONT_DIR="$OUT/khaynjo_site/resources/fonts"
LATIN_MORE='U+00A0-00FF,U+0100-017F,U+2010-2027,U+2030-203A,U+20A0-20BF,U+2190-2193'
# Glyphs the shaper splits a character into before it looks the glyphs up:
# Thai / Lao SARA AM (ำ → ํ + า, ຳ → ໍ + າ), the two-part vowels of Bengali,
# Oriya, Tamil, Telugu, Kannada, Malayalam, Sinhala, Khmer and Tibetan, and
# the nuktas of decomposed letters. The packs rarely use these on their own,
# so a subset cut to the packs' characters drops them and draws □ in their
# place (seen 2026-11-24: Thai ทำ, คำ). Kept in every face; a face without
# the script ignores them.
SHAPER_PARTS='U+0E32,U+0E4D,U+0EB2,U+0ECD,U+093C,U+09BC,U+09BE,U+09C7,U+09D7,U+0A3C,U+0B3C,U+0B3E,U+0B47,U+0B56,U+0B57,U+0BBE,U+0BC6,U+0BC7,U+0BD7,U+0C46,U+0C56,U+0CBF,U+0CC2,U+0CC6,U+0CCA,U+0CD5,U+0CD6,U+0D3E,U+0D46,U+0D47,U+0D57,U+0DCA,U+0DCF,U+0DD9,U+0DDC,U+0DDF,U+0F71,U+0F72,U+0F74,U+0F80,U+1025,U+102E,U+1031,U+17C1'

if [[ ! -d "$FONT_DIR" ]]; then
  echo "error: no fonts at $FONT_DIR" >&2
  exit 1
fi
WS="$(cd "$SITE/../.." && pwd)"
cargo build -q --release --manifest-path "$WS/Cargo.toml" -p font-tools
FONT_TOOLS="$WS/target/release/font-tools"

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
# One line holding every distinct character of the sources.
# Site copy (src/*.rs) and every language pack (translations/*.tsv): the script
# faces keep exactly the characters the translated page can draw.
cat "$SITE"/src/*.rs "$SITE"/translations/*.tsv | LC_ALL=C.UTF-8 grep -o . | LC_ALL=C.UTF-8 sort -u | tr -d '\n' > "$WORK/chars.txt"
if [[ "$(LC_ALL=C.UTF-8 wc -m < "$WORK/chars.txt")" -lt 60 ]]; then
  echo "error: could not read the site's characters from $SITE/src" >&2
  exit 1
fi
# Rust `\u{f04c}` escapes are four source characters, not the glyph. Pull
# those codepoints so FA solid (and any other PUA icons) survive subsetting
# — otherwise shelf play/pause chips paint □ tofu on the live site.
FA_RANGES=""
while read -r hex; do
  [[ -n "$hex" ]] || continue
  if [[ -n "$FA_RANGES" ]]; then
    FA_RANGES+=","
  fi
  FA_RANGES+="U+${hex}"
done < <(grep -ohE '\\u\{[0-9a-fA-F]+\}' "$SITE"/src/*.rs | sed -E 's/\\u\{([0-9a-fA-F]+)\}/\1/' | tr 'a-f' 'A-F' | sort -u)
if [[ -z "$FA_RANGES" ]]; then
  # Shelf chips in ui.rs / main.rs — keep even if grep misshapes.
  FA_RANGES='U+F04B,U+F04C,U+F053,U+F054,U+F067,U+F068'
fi

# Pin Baloo 2 to the instance ui.rs asks for (FontMember weight: 720.0).
if [[ -f "$FONT_DIR/Baloo2-Variable.ttf" ]]; then
  before_pin="$(stat -c %s "$FONT_DIR/Baloo2-Variable.ttf")"
  if "$FONT_TOOLS" instance "$FONT_DIR/Baloo2-Variable.ttf" \
      wght=720 \
      -o "$WORK/Baloo2-Variable.ttf" > "$WORK/pin.txt" 2>&1; then
    cp "$WORK/Baloo2-Variable.ttf" "$FONT_DIR/Baloo2-Variable.ttf"
    after_pin="$(stat -c %s "$FONT_DIR/Baloo2-Variable.ttf")"
    echo "Pinned Baloo2-Variable.ttf wght=720: $(( before_pin / 1024 )) KB → $(( after_pin / 1024 )) KB"
  else
    echo "note: Baloo2 pin skipped — $(tr '\n' ' ' < "$WORK/pin.txt")" >&2
  fi
fi

before=0
after=0
count=0
for font in "$FONT_DIR"/*.ttf "$FONT_DIR"/*.otf "$OUT"/makepad_widgets/resources/LiberationMono-Regular.ttf "$OUT"/makepad_widgets/resources/IBMPlexSans-Text.ttf "$OUT"/makepad_widgets/resources/IBMPlexSans-SemiBold.ttf; do
  [[ -f "$font" ]] || continue
  name="$(basename "$font")"
  ranges="U+0020-007E,$SHAPER_PARTS"
  case "$name" in
    Noto*) ;;                       # a script face: its Latin is never drawn
    fa-solid*) ranges="$ranges,$FA_RANGES" ;;  # PUA icons from `\u{…}` in sources
    *) ranges="$ranges,$LATIN_MORE" ;;
  esac
  if ! "$FONT_TOOLS" subset "$font" --output-file="$WORK/$name" \
      --text-file="$WORK/chars.txt" --unicodes="$ranges" \
      --layout-features='*' --notdef-outline --no-hinting --obfuscate-names \
      > "$WORK/log.txt" 2>&1; then
    echo "error: font-tools subset failed on $name" >&2
    cat "$WORK/log.txt" >&2
    exit 1
  fi
  was="$(stat -c %s "$font")"
  now="$(stat -c %s "$WORK/$name")"
  # A face that did not get smaller (already a subset) is left as it is.
  if (( now < was )); then
    cp "$WORK/$name" "$font"
  else
    now="$was"
  fi
  before=$(( before + was ))
  after=$(( after + now ))
  count=$(( count + 1 ))
done
if (( count == 0 )); then
  echo "error: no font matched in $FONT_DIR" >&2
  exit 1
fi
echo "Subset $count fonts: $(( before / 1024 )) KB → $(( after / 1024 )) KB ($(LC_ALL=C.UTF-8 wc -m < "$WORK/chars.txt") characters in the sources)"

# Drop Makepad widget faces / icon packs this site never declares. cargo-makepad
# copies the whole widgets resource tree into the staged package; browsers do
# not need NewCMMath / emoji / unused Plex italics on the wire or the CDN.
WIDGETS="$OUT/makepad_widgets/resources"
if [[ -d "$WIDGETS" ]]; then
  dropped=0
  for junk in \
      NewCMMath-Regular.otf \
      NotoColorEmoji.ttf \
      NotoSans-Regular.ttf \
      jetbrains_mono_variable.ttf \
      IBMPlexSans-Italic.ttf \
      IBMPlexSans-BoldItalic.ttf \
      LXGWWenKaiBold.ttf \
      LXGWWenKaiRegular.ttf; do
    if [[ -f "$WIDGETS/$junk" ]]; then
      rm -f "$WIDGETS/$junk"
      dropped=$(( dropped + 1 ))
    fi
  done
  if [[ -d "$WIDGETS/icons" ]]; then
    rm -rf "$WIDGETS/icons"
    dropped=$(( dropped + 1 ))
  fi
  # Widget fa-solid is unused when the site ships its own under khaynjo_site.
  if [[ -f "$FONT_DIR/fa-solid-900.ttf" && -f "$WIDGETS/fa-solid-900.ttf" ]]; then
    rm -f "$WIDGETS/fa-solid-900.ttf"
    dropped=$(( dropped + 1 ))
  fi
  if (( dropped > 0 )); then
    echo "Dropped $dropped unused makepad_widgets resource(s) from staging"
  fi
fi
