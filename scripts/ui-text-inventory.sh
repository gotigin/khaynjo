#!/usr/bin/env bash
# Visible-text inventory: every long text a screen shows outside an ℹ tip.
#
# Owner rule (DESIGN.md "Explanations live in ℹ"): explanations go in the
# heading's InfoHelp tip — never a grey paragraph, an instruction line or a
# status restating what a control shows. The layout guard
# (`layout_labels_carry_no_explanations`) catches literal text in the layout;
# this catches what code paints at run time. Run it before calling a screen
# clean, on a copy of a NEUTRAL demo shop (never a client's books).
#
#   ./scripts/ui-text-inventory.sh khaynjo /path/to/copy-of-demo-data [PIN]
#
# Launches the debug binary on a private Xvfb with --remote (never :0 /
# Wayland), opens the books as Server, unlocks with PIN (default 1234), walks
# every sidebar screen and every Settings row's panel, prints "## screen" then
# "id<TAB>type<TAB>text" for each visible non-ℹ text of MIN+ chars (default
# 30), and quits with /gq. With apps/<app>/cert/ui-text-allowlist.txt (one
# widget id per line, `#` comments) any other id is NEW and the exit code is
# 1. Only data widgets belong in the allowlist (totals, report rows, a status
# with numbers); an explanation belongs in an ℹ, never in the allowlist.
set -uo pipefail
APP="${1:?usage: $0 <app> <data-dir copy> [PIN]}"
DATA="${2:?usage: $0 <app> <data-dir copy> [PIN]}"
PIN="${3:-1234}"
MIN="${MIN:-30}"
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
# Without BIN: build, and take the app from where cargo put it, so an old copy
# in $ROOT/target is never the one read.
if [[ -z "${BIN:-}" ]]; then
  . "$ROOT/scripts/cargo-target-dir.sh"
  (cd "$ROOT" && cargo build -q -p "kumkaj-$APP" --bin "kumkaj-$APP") || { echo "the app does not build" >&2; exit 2; }
  BIN="$(cd "$ROOT" && cargo_target_dir)/debug/kumkaj-$APP"
fi
OUT="$(mktemp -d "${TMPDIR:-/tmp}/ui-text-inv.XXXXXX")"
[[ -x "$BIN" ]] || { echo "no app at $BIN" >&2; exit 2; }
for t in Xvfb curl xdotool; do command -v "$t" >/dev/null || { echo "need $t" >&2; exit 2; }; done

disp=""
for n in $(seq 140 199); do [[ -e /tmp/.X11-unix/X$n ]] || { disp=":$n"; break; }; done
[[ -n "$disp" ]] || { echo "no free display" >&2; exit 2; }
# Tall enough that a screen fits without scrolling (page keys can move focus).
Xvfb "$disp" -screen 0 1600x3000x24 -nolisten tcp >/dev/null 2>&1 &
xvfb=$!
for _ in $(seq 1 50); do [[ -S /tmp/.X11-unix/X${disp#:} ]] && break; sleep 0.1; done
cd "$ROOT"
env -u WAYLAND_DISPLAY XDG_SESSION_TYPE=x11 DISPLAY="$disp" \
  KUMKAJ_DATA_DIR="$DATA" KUMKAJ_PRINT_SINK=off "$BIN" --remote >"$OUT/app.log" 2>&1 &
app=$!
cleanup() {
  [[ -n "${port:-}" ]] && curl -s "http://127.0.0.1:$port/gq" >/dev/null 2>&1
  sleep 1; kill "$app" "$xvfb" 2>/dev/null
}
trap cleanup EXIT
port=""
for _ in $(seq 1 240); do
  port=$(grep -o 'listening on 127.0.0.1:[0-9]*' "$OUT/app.log" 2>/dev/null | head -1 | grep -o '[0-9]*$')
  [[ -n "$port" ]] && break; sleep 0.25
done
[[ -n "$port" ]] || { echo "app did not start (see $OUT/app.log)" >&2; exit 2; }
r() { curl -s "http://127.0.0.1:$port/$1"; }
widgets() { # id<TAB>type<TAB>x<TAB>y<TAB>w<TAB>h<TAB>text
  r snap | tr '}' '\n' | grep -o '"i":"[^"]*","ty":"[^"]*","r":\[[^]]*\],"w":[0-9]*,"t":"[^"]*"' |
    sed -E 's/"i":"([^"]*)","ty":"([^"]*)","r":\[([^,]*),([^,]*),([^,]*),([^]]*)\],"w":[0-9]*,"t":"(.*)"$/\1\t\2\t\3\t\4\t\5\t\6\t\7/'
}
clk() { # click the first visible widget with this id
  # By its rect alone: a text field carries "val", not "t", so `widgets`
  # never lists it (the PIN field could not be clicked).
  local line x y w h
  line=$(r snap | tr '}' '\n' | grep -o "\"i\":\"$1\",\"ty\":\"[^\"]*\",\"r\":\[[^]]*\]" | head -1 |
    sed -E 's/.*"r":\[([^,]*),([^,]*),([^,]*),([^]]*)\]$/\1\t\2\t\3\t\4/')
  [[ -z "$line" ]] && return 1
  IFS=$'\t' read -r x y w h <<<"$line"
  r "click?x=$(( ${x%.*} + ${w%.*} / 2 ))&y=$(( ${y%.*} + ${h%.*} / 2 ))&wait=1" >/dev/null
}
long() { widgets | awk -F'\t' -v n="$MIN" '$2 != "InfoHelp" && $2 != "Button" && length($7) >= n {print $1 "\t" $2 "\t" $7}'; }
dump() { long; }

wid=""
for _ in $(seq 1 60); do
  wid=$(DISPLAY=$disp xdotool search --onlyvisible --pid "$app" 2>/dev/null | head -1)
  [[ -z "$wid" ]] && wid=$(DISPLAY=$disp xdotool search --onlyvisible --name "Khaynjo|Kumkaj" 2>/dev/null | head -1)
  [[ -n "$wid" ]] && break; sleep 0.25
done
[[ -n "$wid" ]] && DISPLAY=$disp xdotool windowsize "$wid" 1600 2900
sleep 3
clk device_role_server_on || clk device_role_server
sleep 3
# The PIN field by its id: the fixed point (600, 284) missed it in Kirano,
# Tabiyat and Moklanjo, so they stayed locked and the walk found no screen.
clk lock_pin_input || r "click?x=600&y=284&wait=1" >/dev/null
r "t?t=$PIN" >/dev/null; sleep 0.3; clk pin_ok; sleep 4
{
  rails=$(widgets | awk -F'\t' '$1 ~ /^rail_/ && $2 == "Button" {print $1 "\t" $7}')
  while IFS=$'\t' read -r id label; do
    [[ -z "$id" || "$label" =~ ^[[:space:]]*(Lock)$ ]] && continue
    # The id was read while one screen was selected ("_on"); after the first
    # click another one is, so try both forms (the app opens on the screen
    # used last, and that one was skipped until 2026-11-17).
    clk "${id%_on}" || clk "${id%_on}_on" || continue; sleep 1.5
    echo "## $label"; dump
    # Settings is one list of rows (2026-11-15: it holds the sidebar): each
    # row's face opens its screen or panel. Rows that are sidebar screens
    # were walked above; every other row is a Settings panel. (Until
    # 2026-11-17 this looked for the old `settings_hub_*` buttons, found
    # none, and silently walked no panel.)
    on_list() { widgets | awk -F'\t' '$1 == "sidebar_enable_all" {f=1} END {exit !f}'; }
    if on_list; then
      faces=$(widgets | awk -F'\t' '$1 == "face" && $2 == "Button" {print $3 "\t" $4 "\t" $6 "\t" $7}')
      while IFS=$'\t' read -r fx fy fh name; do
        [[ -z "$name" ]] && continue
        awk -F'\t' -v n="$name" '$2 == n {f=1} END {exit !f}' <<<"$rails" && continue
        for _ in 1 2 3; do on_list && break; clk header_back; sleep 1; done
        # Back can be hidden on a panel; the Settings rail item (plain or
        # selected "_on") opens the list again.
        on_list || { clk "${id%_on}_on" || clk "${id%_on}"; sleep 1.2; }
        on_list || continue
        # The row's left part: its ↑ / ↓ sit on the right.
        r "click?x=$(( ${fx%.*} + 60 ))&y=$(( ${fy%.*} + ${fh%.*} / 2 ))&wait=1" >/dev/null; sleep 1.5
        echo "## $label / $name"; dump
      done <<<"$faces"
    fi
  done <<<"$rails"
} | tee "$OUT/inventory.txt"

# A walk that saw no screen proves nothing (until 2026-12-06 three apps
# "passed" that way: the unlock had missed the PIN field).
if ! grep -q "^## " "$OUT/inventory.txt"; then
  echo "walked no screen — the unlock or the sidebar was not found (see $OUT/app.log)" >&2
  exit 2
fi

allow="$ROOT/apps/$APP/cert/ui-text-allowlist.txt"
if [[ -f "$allow" ]]; then
  new=$(grep -v '^## ' "$OUT/inventory.txt" | grep . | while IFS=$'\t' read -r id _ text; do
    grep -qxF "$id" <(grep -v '^#' "$allow") || printf '%s\t%s\n' "$id" "$text"
  done)
  if [[ -n "$new" ]]; then
    echo; echo "NEW long texts (not in ${allow#$ROOT/}) — make explanations ℹ tips, or allow data lines:" >&2
    printf '%s\n' "$new" >&2
    exit 1
  fi
fi
echo; echo "inventory: $OUT/inventory.txt"
