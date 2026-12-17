#!/usr/bin/env bash
# Flag any self.sync_*/paint_*/show_*/set_status/go call made while an
# app_state() guard (`st`) is still in scope. Those helpers lock app_state()
# themselves; std Mutex is non-reentrant, so calling them under a live
# guard deadlocks the UI thread (order-type chip freeze, 2026-10-22).
# Heuristic: brace-depth tracking over rustfmt-formatted UI code — every
# file the shell lives in (main.rs, app/, widgets/), not main.rs alone:
# since the shell was split into src/app/ a main.rs-only scan saw nothing.
# runtime.rs too: the worker helpers live there.
set -euo pipefail
cd "$(dirname "$0")/.."
awk '
function count(ch, s,   n,i,c) { n=0; for(i=1;i<=length(s);i++){ c=substr(s,i,1); if(c==ch) n++ } return n }
BEGIN { flags=0 }
FNR == 1 { depth=0; guard=0; guarddepth=0; guardline=0 }
{
  line=$0
  opens=count("{", line); closes=count("}", line)
  if (guard && line ~ /drop\(st\)/) guard=0
  # sync_* / paint_* / show_* repaint helpers lock app_state() too (Settings
  # Standard size and Moklanjo Settings hub hung this way, 2026-11-07).
  # paint_choice_pair only flips two faces and never locks.
  if (guard && line ~ /self\.(sync_[a-z_]+|paint_[a-z_]+|set_status|show_(warn|ok|snack|error|kind|work_status|shown)|put_(status_line|snack)|go|go_peer)\(cx/ && line !~ /self\.paint_choice_pair\(/ && depth >= guarddepth) {
    printf "FLAG %s:%d (guard from %d): %s\n", FILENAME, FNR, guardline, line; flags++
  }
  # app_t() locks app_state() for the language: under a live guard it
  # deadlocks too (Menu template download froze Khaynjo, 2026-11-13). Use
  # st.t() while holding the guard.
  if (guard && line ~ /(^|[^_.a-z])(app_t|app_shown)\(/ && depth >= guarddepth) {
    printf "FLAG %s:%d (guard from %d): %s\n", FILENAME, FNR, guardline, line; flags++
  }
  # Re-aiming the SMS worker waits for its look at the books to end (up to
  # half a second while SQLite is busy): under a live guard every thread that
  # wants app_state() waits with it (unlock, review 2026-12-06 item 48).
  # sms_gateway::watch directly or through the backup / worker helpers.
  if (guard && line ~ /(sms_gateway::watch|start_auto_backups|retarget_auto_backups|retarget_background_workers_for_books)\(/ && depth >= guarddepth) {
    printf "FLAG %s:%d (guard from %d): %s\n", FILENAME, FNR, guardline, line; flags++
  }
  if (line ~ /let (mut )?st = app_state\(\)\.lock\(\)/) {
    guard=1; guardline=FNR; guarddepth=depth + opens - closes
  }
  depth += opens - closes
  if (guard && depth < guarddepth) guard=0
}
END { if (flags > 0) exit 1 }
' src/main.rs src/runtime.rs src/app/*.rs src/widgets/*.rs
echo "lock-guard scan clean"
