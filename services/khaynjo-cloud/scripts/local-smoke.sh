#!/usr/bin/env bash
# Local smoke — a throwaway Postgres only: never your dev database, never AWS RDS.
# Never set DEV_AUTH_BYPASS=1 on AWS.
# Billing: mock sandbox path (no Paddle keys required).
# Full LAN stack: ./khaynjo-dev
set -euo pipefail
cd "$(dirname "$0")/.."
# shellcheck disable=SC1091
source ./scripts/dev-lib.sh
# A throwaway Postgres (scripts/throwaway-services.sh), never your dev database: the API's
# migrations and the smoke's rows go into an empty database that vanishes when this script ends.
WS="$(cd ../.. && pwd)"
SMOKE_DB="khaynjo-smoke-$$"
trap '"$WS/scripts/throwaway-services.sh" stop "$SMOKE_DB"' EXIT
DATABASE_URL="$("$WS/scripts/throwaway-services.sh" postgres "$SMOKE_DB" khaynjo khaynjo_cloud)"
export DATABASE_URL
export PSQL="docker exec -i throwaway-$SMOKE_DB psql -U khaynjo -h 127.0.0.1 -d khaynjo_cloud -qtA"
export FIREBASE_PROJECT_ID='khaynjo-2b2a2'
export HOST=127.0.0.1
# Avoid clashing with whatever else may already own :8080 on a busy host.
export PORT="${PORT:-18080}"
export DEV_AUTH_BYPASS=1
export BILLING_ENABLED=1
export BILLING_MODE=sandbox
export BILLING_DEFAULT_PROVIDER=mock
export BILLING_ALLOW_MOCK=1
export BILLING_SUCCESS_URL='http://127.0.0.1:8012/account?billing=success'
export BILLING_CANCEL_URL='http://127.0.0.1:8012/account?billing=cancel'
export PUBLIC_API_BASE="http://127.0.0.1:${PORT}"
export MAIL_ENABLED=0
export RUST_LOG=info

cargo build -q
khaynjo_require_free_port "$PORT"
sleep 0.3
./target/debug/khaynjo-cloud > /tmp/khaynjo-cloud-smoke.log 2>&1 &
PID=$!
trap 'kill $PID 2>/dev/null || true; "$WS/scripts/throwaway-services.sh" stop "$SMOKE_DB"' EXIT
ready=0
for _ in $(seq 1 40); do
  if ! kill -0 "$PID" 2>/dev/null; then
    echo "khaynjo-cloud exited early — log:"
    cat /tmp/khaynjo-cloud-smoke.log
    exit 1
  fi
  if curl -sf "http://127.0.0.1:${PORT}/healthz" | grep -q '"ok":true'; then
    ready=1
    break
  fi
  sleep 0.25
done
if [[ "$ready" != 1 ]]; then
  echo "healthz never became ready on :${PORT}"
  cat /tmp/khaynjo-cloud-smoke.log
  exit 1
fi

# The checks are scripts/shop-smoke.sh — sign-in, an account's shops, each
# shop's own entitlement and what it gates, mock checkout. (The block that
# stood here bought the removed steady / swift / priority plans.) It makes two
# new accounts and three new shops on every run — in the throwaway database, which
# vanishes afterwards. PSQL (set above) points at it, so the "after the term"
# checks run too.
echo "=== khaynjo-cloud local smoke (incl. billing mock) ==="
BASE="http://127.0.0.1:${PORT}" ./scripts/shop-smoke.sh
