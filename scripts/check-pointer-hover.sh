#!/usr/bin/env bash
# The highlight follows the real pointer on Linux X11.
#
#   ./scripts/check-pointer-hover.sh          # builds the debug app unless BIN is set
#
# Two cases a shop owner met on a Linux desktop (2026-12-18):
#   1. Rest the pointer on a list row and turn the wheel: every row that
#      slid under the pointer stayed lit, not only the one now under it.
#   2. Move the pointer off the window: the last row or button stayed lit.
# Both lived in Makepad's X11 backend (patches/makepad/
# pointer_leave_and_wheel_release.rs.patch): the wheel's button release went
# on as a mouse-up that emptied the hover record without a HoverOut, and the
# pointer leaving the window was never reported.
#
# Real X11 input on a private Xvfb (never :0 / Wayland): xdotool moves the
# pointer and turns the wheel. Input sent through --remote skips the X11
# backend, so it could not show either case; --remote only opens Settings and
# reads the rows' rects and the window's pixels. Seeds the neutral demo books
# (Demo Kitchen) into a temp folder. Exit 0 when exactly the row under the
# pointer is lit after the wheel and no row is lit once the pointer is off
# the window; 1 when not; 2 when it could not run.
set -uo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
# Without BIN: build, and take the app from where cargo put it, so an old copy
# in $ROOT/target is never the one tested.
if [[ -z "${BIN:-}" ]]; then
  cd "$ROOT"
  . "$ROOT/scripts/cargo-target-dir.sh"
  cargo build -q -p kumkaj-khaynjo --bin kumkaj-khaynjo || { echo "the app does not build" >&2; exit 2; }
  BIN="$(cargo_target_dir)/debug/kumkaj-khaynjo"
fi
[[ -x "$BIN" ]] || { echo "no app at $BIN" >&2; exit 2; }
for t in Xvfb curl xdotool convert; do
  command -v "$t" >/dev/null || { echo "need $t" >&2; exit 2; }
done
OUT="$(mktemp -d "${TMPDIR:-/tmp}/pointer-hover.XXXXXX")"
DATA="$OUT/data"

cd "$ROOT"
if ! SEED_DATA_DIR="$DATA" KUMKAJ_PRINT_SINK=off cargo test -q -p kumkaj-khaynjo \
  --test visual_seed -- --ignored --exact seed_visual >"$OUT/seed.log" 2>&1; then
  echo "could not seed the demo books (see $OUT/seed.log)" >&2
  exit 2
fi

disp=""
for n in $(seq 140 199); do [[ -e /tmp/.X11-unix/X$n ]] || { disp=":$n"; break; }; done
[[ -n "$disp" ]] || { echo "no free display" >&2; exit 2; }
Xvfb "$disp" -screen 0 1280x900x24 -nolisten tcp >/dev/null 2>&1 &
xvfb=$!
for _ in $(seq 1 50); do [[ -S /tmp/.X11-unix/X${disp#:} ]] && break; sleep 0.1; done
env -u WAYLAND_DISPLAY XDG_SESSION_TYPE=x11 DISPLAY="$disp" \
  KUMKAJ_DATA_DIR="$DATA" KUMKAJ_PRINT_SINK=off \
  KUMKAJ_SMOKE_AUTO_SERVER=1 KUMKAJ_SMOKE_AUTO_UNLOCK=1234 \
  "$BIN" --remote >"$OUT/app.log" 2>&1 &
app=$!
port=""
cleanup() {
  [[ -n "$port" ]] && curl -s "http://127.0.0.1:$port/gq" >/dev/null 2>&1
  sleep 1; kill "$app" "$xvfb" 2>/dev/null
}
trap cleanup EXIT
for _ in $(seq 1 240); do
  port=$(grep -o 'listening on 127.0.0.1:[0-9]*' "$OUT/app.log" 2>/dev/null | head -1 | grep -o '[0-9]*$')
  [[ -n "$port" ]] && break; sleep 0.25
done
[[ -n "$port" ]] || { echo "app did not start (see $OUT/app.log)" >&2; exit 2; }
r() { curl -s "http://127.0.0.1:$port/$1"; }
x() { DISPLAY="$disp" xdotool "$@"; }
widgets() { # id<TAB>type<TAB>x<TAB>y<TAB>w<TAB>h<TAB>text
  r snap | tr '}' '\n' | grep -o '"i":"[^"]*","ty":"[^"]*","r":\[[^]]*\],"w":[0-9]*,"t":"[^"]*"' |
    sed -E 's/"i":"([^"]*)","ty":"([^"]*)","r":\[([^,]*),([^,]*),([^,]*),([^]]*)\],"w":[0-9]*,"t":"(.*)"$/\1\t\2\t\3\t\4\t\5\t\6\t\7/'
}
clk_rail() { # click the rail button with this label (through --remote)
  # Rail ids are slots: the labels follow the shop's own sidebar order.
  local line x y w h
  line=$(widgets | awk -F'\t' -v t="$1" '$1 ~ /^rail_/ && $2 == "Button" && $7 == t {print $3 "\t" $4 "\t" $5 "\t" $6; exit}')
  [[ -z "$line" ]] && return 1
  IFS=$'\t' read -r x y w h <<<"$line"
  r "click?x=$(( ${x%.*} + ${w%.*} / 2 ))&y=$(( ${y%.*} + ${h%.*} / 2 ))&wait=1" >/dev/null
}

wid=""
for _ in $(seq 1 120); do
  wid=$(x search --onlyvisible --pid "$app" 2>/dev/null | head -1)
  [[ -z "$wid" ]] && wid=$(x search --onlyvisible --name "Khaynjo|Kumkaj" 2>/dev/null | head -1)
  [[ -n "$wid" ]] && break; sleep 0.25
done
[[ -n "$wid" ]] || { echo "no app window (see $OUT/app.log)" >&2; exit 2; }
on_list() { widgets | awk -F'\t' '$1 == "sidebar_enable_all" {f=1} END {exit !f}'; }
# Settings opens on its grouped home (since 2026-12-22); the show / order
# list is on its own Sidebar page, reached by the "Sidebar: …" row.
clk_btn() { # click the first Button whose text starts with this
  local line x y w h
  line=$(widgets | awk -F'\t' -v t="$1" '$2 == "Button" && index($7, t) == 1 {print $3 "\t" $4 "\t" $5 "\t" $6; exit}')
  [[ -z "$line" ]] && return 1
  IFS=$'\t' read -r x y w h <<<"$line"
  r "click?x=$(( ${x%.*} + ${w%.*} / 2 ))&y=$(( ${y%.*} + ${h%.*} / 2 ))&wait=1" >/dev/null
}
for _ in $(seq 1 40); do
  on_list && break
  if clk_btn "Sidebar:"; then :
  elif widgets | grep -q "^sg_head_"; then
    # The Sidebar row sits below the fold on a short window: wheel down.
    x mousemove --window "$wid" 600 400 click --repeat 5 5
  else clk_rail Settings; fi
  sleep 0.5
done
on_list || { widgets >"$OUT/widgets.txt"; echo "Settings did not open (see $OUT/app.log, $OUT/widgets.txt)" >&2; exit 2; }
sleep 1
eval "$(x getwindowgeometry --shell "$wid")" # X Y WIDTH HEIGHT
win_x=$X; win_y=$Y; win_w=$WIDTH; win_h=$HEIGHT

# Rows of the Settings list: their face buttons, in window coordinates.
rows() { widgets | awk -F'\t' '$1 == "face" && $2 == "Button" {print int($3) "\t" int($4) "\t" int($5) "\t" int($6) "\t" $7}'; }
# Lit rows in a fresh grab of the window: a row's own background is sampled
# beside its top edge, right of its name and left of its ↑ ↓ and switch.
lit_rows() {
  local png="$OUT/$1.png" n=0 rx ry rw rh name pix
  curl -s "http://127.0.0.1:$port/g?raw=1" -o "$png"
  [[ -s "$png" ]] || { echo "no window grab" >&2; exit 2; }
  while IFS=$'\t' read -r rx ry rw rh name; do
    [[ -z "$rx" ]] && continue
    (( ry + 6 < 0 || ry + 6 >= win_h )) && continue
    pix=$(convert "$png" -format "%[fx:int(255*p{$((rx + rw / 2)),$((ry + 6))}.r)] %[fx:int(255*p{$((rx + rw / 2)),$((ry + 6))}.g)]" info: 2>/dev/null)
    read -r pr pg <<<"$pix"
    if (( pr > 110 && pg < 80 )); then n=$((n + 1)); echo "  lit: $name" >&2; fi
  done < <(rows)
  echo "$n"
}

target=$(rows | awk -F'\t' -v h="$win_h" '$2 > h / 3 && $2 < h / 2 {print; exit}')
[[ -n "$target" ]] || { echo "no Settings row near the middle of the window" >&2; exit 2; }
IFS=$'\t' read -r tx ty tw th tname <<<"$target"
px=$((win_x + tx + tw / 2)); py=$((win_y + ty + th / 2))
x mousemove "$px" "$py"; sleep 1
before=$(lit_rows rest)
for _ in 1 2 3; do x click 5; sleep 0.5; done
sleep 1
after=$(lit_rows wheel)
x mousemove $((win_x + win_w + 40)) "$py"; sleep 1.2
outside=$(lit_rows outside)

fail=0
echo "pointer on \"$tname\": $before row(s) lit"
echo "after three wheel detents under the still pointer: $after row(s) lit (want 1)"
echo "pointer off the window: $outside row(s) lit (want 0)"
(( before == 1 )) || { echo "FAIL: resting on a row did not light exactly that row" >&2; fail=1; }
(( after == 1 )) || { echo "FAIL: rows the wheel slid under the pointer stayed lit" >&2; fail=1; }
(( outside == 0 )) || { echo "FAIL: a row stayed lit after the pointer left the window" >&2; fail=1; }
echo "grabs: $OUT"
exit "$fail"
