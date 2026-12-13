#!/usr/bin/env bash
# Run an app's tests (default: all four) with fake `lp` / `lpr` / `xdg-open`
# first on PATH and fail if any test reached the OS printer or opener. Tests
# capture print jobs (print_share::PrintSink::Capture), use `__sim_*` queues
# and loopback sockets, and assert on their text/bytes instead — paper is
# never the test oracle (2026-10-23: a LAN test printed on every run; 2026-11-28:
# a KOT printer that keeps throwing paper until its roll is empty).
#
#   ./scripts/check-tests-never-print.sh              # khaynjo kirano tabiyat moklanjo
#   ./scripts/check-tests-never-print.sh khaynjo      # one app
#   ./scripts/check-tests-never-print.sh kirano -- --lib print_share   # + cargo test args
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
APPS=(khaynjo kirano tabiyat moklanjo)
if [[ $# -gt 0 && "$1" != -* ]]; then
  APPS=("$1")
  shift
fi
[[ "${1:-}" == "--" ]] && shift
FAKE="$(mktemp -d)"
LOG="$FAKE/calls.log"
: > "$LOG"
trap 'rm -rf "$FAKE"' EXIT
for tool in lp lpr xdg-open; do
  printf '#!/bin/sh\necho "%s $*" >> "%s"\n' "$tool" "$LOG" > "$FAKE/$tool"
  chmod +x "$FAKE/$tool"
done
cd "$ROOT"
status=0
for app in "${APPS[@]}"; do
  echo "== $app"
  PATH="$FAKE:$PATH" cargo test -p "kumkaj-$app" --quiet "$@" || status=$?
done
if [ -s "$LOG" ]; then
  echo "FAIL: tests handed jobs to the OS printer/opener:" >&2
  cat "$LOG" >&2
  exit 1
fi
[ "$status" -eq 0 ] || echo "(tests failed — see above; the no-print check itself is clean)" >&2
echo "no-print check clean: tests never reached lp / lpr / xdg-open"
exit "$status"
