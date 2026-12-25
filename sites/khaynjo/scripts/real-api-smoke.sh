#!/usr/bin/env bash
# Isolated real-api site smoke: throwaway Postgres + Auth Emulator + mock API +
# a copy of sites/khaynjo/public with API/Auth overrides injected, then
# headless Chromium checks (scripts/real-api.mjs).
#
# Never touches the owner's ./khaynjo-dev containers, AWS, or Firebase Hosting.
# Never rewrites tracked site files.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../../.." && pwd)"
SITE_ROOT="$ROOT/sites/khaynjo"
CLOUD="$ROOT/services/khaynjo-cloud"
WORK="$ROOT/target/real-api-smoke/run-$$"
PUBLIC_SRC="$SITE_ROOT/public"

# A built public/ older than its sources would test yesterday's site: missing
# pages, false failures or false passes. Stop before starting anything.
if [[ -d "$PUBLIC_SRC/shop" && -f "$PUBLIC_SRC/js/shop.js" ]]; then
  stale=""
  if [[ -f "$PUBLIC_SRC/build-id.txt" ]]; then
    stale="$(find "$SITE_ROOT"/{static,translations,client,src,shell,resources} \
      "$SITE_ROOT"/*-template.html "$SITE_ROOT/Cargo.toml" "$ROOT/sites/_shared" \
      "$ROOT"/apps/khaynjo/docs/{PRIVACY,CANCELLATION}.md \
      -type f -newer "$PUBLIC_SRC/build-id.txt" -print -quit)"
  else
    stale="public/build-id.txt is missing"
  fi
  if [[ -n "$stale" ]]; then
    echo "error: sites/khaynjo/public is older than the site sources (${stale#"$ROOT"/})" >&2
    echo "rebuild it first: ./sites/khaynjo/scripts/preview-web.sh --no-serve" >&2
    exit 1
  fi
fi
mkdir -p "$WORK"

listening() { (exec 3<>"/dev/tcp/127.0.0.1/$1") 2>/dev/null; }
free_port() {
  local p=$1
  while listening "$p"; do p=$((p + 1)); (( p < $1 + 200 )) || { echo "no free port near $1" >&2; exit 1; }; done
  echo "$p"
}

API_PORT="$(free_port 18180)"
SITE_PORT="$(free_port 18012)"
AUTH_PORT="$(free_port 19112)"
HUB_PORT="$(free_port $((AUTH_PORT - 4700)))"
LOG_PORT="$(free_port $((AUTH_PORT - 4600)))"

SMOKE_DB="realapi-$$"
API_PID=""
EMU_PID=""
SITE_PID=""

cleanup() {
  [[ -n "$SITE_PID" ]] && kill "$SITE_PID" 2>/dev/null || true
  [[ -n "$API_PID" ]] && kill "$API_PID" 2>/dev/null || true
  [[ -n "$EMU_PID" ]] && kill "$EMU_PID" 2>/dev/null || true
  [[ -n "${REAL_API_DATABASE_URL:-}" ]] || "$ROOT/scripts/throwaway-services.sh" stop "$SMOKE_DB" 2>/dev/null || true
}
trap cleanup EXIT

echo "=== real-api smoke workdir $WORK ==="

# --- throwaway Postgres ---
# REAL_API_DATABASE_URL: an empty database you made yourself (no docker, e.g.
# a cloud container's own Postgres); otherwise a throwaway docker Postgres.
if [[ -n "${REAL_API_DATABASE_URL:-}" ]]; then
  DATABASE_URL="$REAL_API_DATABASE_URL"
else
  DATABASE_URL="$("$ROOT/scripts/throwaway-services.sh" postgres "$SMOKE_DB" khaynjo khaynjo_cloud)"
fi
echo "Postgres: $DATABASE_URL"

# --- Auth Emulator (throwaway config under $WORK) ---
mkdir -p "$WORK/emulator" "$WORK/firebase-cli-config"
cat > "$WORK/emulator/firebase.json" <<EOF
{
  "emulators": {
    "auth": { "host": "127.0.0.1", "port": $AUTH_PORT },
    "hub": { "host": "127.0.0.1", "port": $HUB_PORT },
    "logging": { "host": "127.0.0.1", "port": $LOG_PORT },
    "ui": { "enabled": false }
  }
}
EOF
FIREBASE_BIN="${FIREBASE_BIN:-$(command -v firebase || true)}"
[[ -n "$FIREBASE_BIN" ]] || { echo "firebase CLI not found" >&2; exit 1; }
(
  cd "$WORK/emulator"
  env -u GOOGLE_APPLICATION_CREDENTIALS XDG_CONFIG_HOME="$WORK/firebase-cli-config" CI=1 \
    "$FIREBASE_BIN" emulators:start --only auth --project khaynjo-2b2a2 --config firebase.json
) >"$WORK/emulator.log" 2>&1 &
EMU_PID=$!
ready=0
for _ in $(seq 1 90); do
  if curl -sf "http://127.0.0.1:$AUTH_PORT/" 2>/dev/null | grep -q '"ready"'; then
    ready=1
    break
  fi
  if ! kill -0 "$EMU_PID" 2>/dev/null; then
    echo "Auth Emulator exited early:" >&2
    cat "$WORK/emulator.log" >&2
    exit 1
  fi
  sleep 0.5
done
[[ "$ready" == 1 ]] || { echo "Auth Emulator not ready"; cat "$WORK/emulator.log"; exit 1; }
echo "Auth Emulator: http://127.0.0.1:$AUTH_PORT"

# --- build + start API (copy of binary, mock billing, Auth Emulator) ---
(
  cd "$CLOUD"
  cargo build -q
)
TARGET_DIR="$(cd "$CLOUD" && cargo metadata --format-version 1 --no-deps | sed -n 's/.*"target_directory":"\([^"]*\)".*/\1/p')"
BIN_SRC="${TARGET_DIR}/debug/khaynjo-cloud"
[[ -x "$BIN_SRC" ]] || { echo "khaynjo-cloud binary not found after build at $BIN_SRC" >&2; exit 1; }
cp -f "$BIN_SRC" "$WORK/khaynjo-cloud"
chmod +x "$WORK/khaynjo-cloud"

# Fresh env for billing flags only — keep a normal PATH/HOME so the binary runs.
env \
  DATABASE_URL="$DATABASE_URL" \
  FIREBASE_PROJECT_ID=khaynjo-2b2a2 \
  FIREBASE_AUTH_EMULATOR_HOST="127.0.0.1:$AUTH_PORT" \
  HOST=127.0.0.1 \
  PORT="$API_PORT" \
  BILLING_ENABLED=1 \
  BILLING_MODE=sandbox \
  BILLING_DEFAULT_PROVIDER=mock \
  BILLING_ALLOW_MOCK=1 \
  BILLING_SUCCESS_URL="http://127.0.0.1:$SITE_PORT/account?billing=success" \
  BILLING_CANCEL_URL="http://127.0.0.1:$SITE_PORT/account?billing=cancel" \
  PUBLIC_API_BASE="http://127.0.0.1:$API_PORT" \
  MAIL_ENABLED=0 \
  KHAYNJO_OPS_TOKEN=real-api-smoke-ops \
  ONSITE_AGENT_URL="http://127.0.0.1:$SITE_PORT/agent-job" \
  RUST_LOG=info \
  "$WORK/khaynjo-cloud" >"$WORK/api.log" 2>&1 &
API_PID=$!
ready=0
for _ in $(seq 1 60); do
  if curl -sf "http://127.0.0.1:$API_PORT/healthz" | grep -q '"ok":true'; then
    ready=1
    break
  fi
  if ! kill -0 "$API_PID" 2>/dev/null; then
    echo "API exited early:" >&2
    cat "$WORK/api.log" >&2
    exit 1
  fi
  sleep 0.25
done
[[ "$ready" == 1 ]] || { echo "API healthz not ready"; cat "$WORK/api.log"; exit 1; }
echo "API: http://127.0.0.1:$API_PORT"

# --- serve a copy of public/ with API + Auth overrides injected ---
rm -rf "$WORK/www"
if [[ -d "$PUBLIC_SRC/shop" && -f "$PUBLIC_SRC/js/shop.js" ]]; then
  cp -a "$PUBLIC_SRC" "$WORK/www"
else
  # No wasm build here: the shop and account pages are plain HTML, so the
  # static shell and its word lists are enough for this run.
  echo "sites/khaynjo/public not built; using static/ (shop and account pages only)"
  cp -a "$SITE_ROOT/static" "$WORK/www"
  mkdir -p "$WORK/www/i18n"
  cp "$SITE_ROOT"/translations/*.tsv "$WORK/www/i18n/"
fi
# Also pull static CSS if public is thin
if [[ ! -f "$WORK/www/css/shop.css" && -f "$SITE_ROOT/static/css/shop.css" ]]; then
  mkdir -p "$WORK/www/css"
  cp -a "$SITE_ROOT/static/css/." "$WORK/www/css/"
fi

INJECT="<script>window.__SITE_API_BASE__=\"http://127.0.0.1:$API_PORT\";window.__SITE_AUTH_EMULATOR__=\"http://127.0.0.1:$AUTH_PORT\";window.__KUMKAJ_CLOUD_API__=window.__SITE_API_BASE__;window.__KUMKAJ_AUTH_EMULATOR__=window.__SITE_AUTH_EMULATOR__;</script>"
# Inject at the start of <head> in every HTML under www
while IFS= read -r -d '' html; do
  # portable: insert after <head ...>
  awk -v inj="$INJECT" '
    BEGIN { done=0 }
    {
      if (!done && match($0, /<head[^>]*>/)) {
        print substr($0, 1, RSTART+RLENGTH-1)
        print inj
        print substr($0, RSTART+RLENGTH)
        done=1
        next
      }
      print
    }
  ' "$html" >"$html.tmp" && mv "$html.tmp" "$html"
done < <(find "$WORK/www" -type f -name '*.html' -print0)

# Tiny static file server (no npm).
node --input-type=module -e "
import http from 'node:http';
import fs from 'node:fs';
import path from 'node:path';
const root = path.resolve(process.argv[1]);
const port = Number(process.argv[2]);
const types = { '.html':'text/html; charset=utf-8', '.js':'text/javascript; charset=utf-8',
  '.css':'text/css; charset=utf-8', '.png':'image/png', '.svg':'image/svg+xml',
  '.json':'application/json', '.wasm':'application/wasm', '.woff2':'font/woff2' };
http.createServer((req, res) => {
  let u = decodeURIComponent((req.url || '/').split('?')[0]);
  if (!u.startsWith('/')) u = '/' + u;
  let file = path.normalize(path.join(root, u));
  if (!file.startsWith(root)) { res.writeHead(403); res.end(); return; }
  let st;
  try { st = fs.statSync(file); } catch { st = null; }
  if (st?.isDirectory()) file = path.join(file, 'index.html');
  else if (!st && !path.extname(file)) {
    const asDir = path.join(file, 'index.html');
    if (fs.existsSync(asDir)) file = asDir;
  }
  fs.readFile(file, (err, data) => {
    if (err) { res.writeHead(404); res.end('not found'); return; }
    res.writeHead(200, { 'Content-Type': types[path.extname(file)] || 'application/octet-stream' });
    res.end(data);
  });
}).listen(port, '127.0.0.1', () => console.log('site on', port));
" "$WORK/www" "$SITE_PORT" >"$WORK/site.log" 2>&1 &
SITE_PID=$!
sleep 0.3
kill -0 "$SITE_PID" 2>/dev/null || { echo "site server failed"; cat "$WORK/site.log"; exit 1; }
echo "Site: http://127.0.0.1:$SITE_PORT"

CHROMIUM_BIN="${CHROMIUM:-$(command -v chromium || command -v chromium-browser || command -v google-chrome || true)}"
[[ -n "$CHROMIUM_BIN" ]] || { echo "chromium not found" >&2; exit 1; }

export API="http://127.0.0.1:$API_PORT"
export SITE="http://127.0.0.1:$SITE_PORT"
export AUTH_EMU="http://127.0.0.1:$AUTH_PORT"
export CHROMIUM="$CHROMIUM_BIN"
export OPS_TOKEN=real-api-smoke-ops

echo "=== running real-api.mjs ==="
node "$SITE_ROOT/scripts/real-api.mjs"
echo "=== real-api smoke done ==="
