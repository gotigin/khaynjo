#!/usr/bin/env bash
# Run khaynjo.com (Makepad fullpage) in the browser.
# Serves on 0.0.0.0:8012 — open http://127.0.0.1:8012 or http://<LAN_IP>:8012.
# (kumkaj.com runs on :8010; served locally, each site links to the others'
# local ports instead of the public domains.)
#
# Builds debug wasm, injects the 320px min-width shell CSS, then serves.
# For a production-shaped release tree use ./preview-web.sh instead.
#
# Uses cargo-makepad from vendor/makepad-full so packaging matches the
# vendored Makepad the apps build against.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../../.." && pwd)"
SITE="$ROOT/sites/khaynjo"
PKG="$ROOT/target/makepad-wasm-app/debug/khaynjo-site"
PORT="${PORT:-8012}"

lan_ip() {
  local ip=""
  if command -v ip >/dev/null 2>&1; then
    ip="$(ip -4 route get 1.1.1.1 2>/dev/null | awk '{for (i=1;i<=NF;i++) if ($i=="src") {print $(i+1); exit}}' || true)"
  fi
  case "$ip" in
    10.*|172.1[6-9].*|172.2[0-9].*|172.3[0-1].*|192.168.*) echo "$ip" ;;
  esac
}

# A port already in use is refused before any build.
if (exec 3<>"/dev/tcp/127.0.0.1/$PORT") 2>/dev/null; then
  echo "error: port $PORT is already in use (another preview of this site?) — stop that first" >&2
  exit 1
fi

cd "$ROOT"
cargo run -q --manifest-path vendor/makepad-full/tools/cargo_makepad/Cargo.toml -- \
  wasm --no-threads build -p khaynjo-site "$@"

if [[ ! -f "$PKG/index.html" ]]; then
  echo "error: missing $PKG/index.html" >&2
  exit 1
fi

# Overlay static CSS + link it (min-width 320, overflow-x when narrower).
mkdir -p "$PKG/css"
rsync -a "$SITE/static/css/" "$PKG/css/" 2>/dev/null || true
"$SITE/scripts/patch-web-shell.sh" "$PKG/index.html"

LAN="$(lan_ip || true)"
echo "Serving $PKG on 0.0.0.0:${PORT}/ (Ctrl+C to stop)"
echo "    http://127.0.0.1:${PORT}/"
[[ -n "${LAN:-}" ]] && echo "    http://${LAN}:${PORT}/  ← LAN"
echo "    Hard-refresh if an old tab still looks cached."
echo "    Edit → re-run this script (no live wasm hot-reload on this path)."
# Dev = complete local: this site's Firebase Auth Emulator (and product API/DB/Mailpit)
# via scripts/dev-stack.sh runs while this server does; pages served here sign in only there
# and load no Analytics. When this script stops (Ctrl+C, or a TERM to it), it stops only what
# its own start started — an emulator that was already running keeps running.
# DEV_STACK=0 serves the files alone (then nothing can sign in).
if [[ "${DEV_STACK:-1}" != "0" ]]; then
  mkdir -p "$SITE/.dev"
  STACK_RECORD="$SITE/.dev/started-by-$$"
  : > "$STACK_RECORD"
  trap '"$ROOT/scripts/dev-stack.sh" khaynjo stop-recorded "$STACK_RECORD"; rm -f "$STACK_RECORD"' EXIT
  trap 'exit 130' INT TERM
  DEV_STACK_RECORD="$STACK_RECORD" "$ROOT/scripts/dev-stack.sh" khaynjo up
fi
# The server runs as a child, so a TERM to this script (not only Ctrl+C) stops it and the stack.
cargo run -q --manifest-path "$ROOT/Cargo.toml" -p serve-dir -- "$PKG" --bind 0.0.0.0 --port "$PORT" &
SERVER=$!
trap 'kill -TERM "$SERVER" 2>/dev/null || true; exit 130' INT TERM
wait "$SERVER"
