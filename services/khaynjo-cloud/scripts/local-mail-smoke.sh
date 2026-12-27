#!/usr/bin/env bash
# Local sandbox: mock pay → activate → plan confirmation mail in Mailpit (Khaynjo).
# Everything is throwaway (scripts/throwaway-services.sh): an empty Postgres and a Mailpit that
# vanish when this script ends — never your dev database, never AWS / SES (dev mail never leaves
# this machine; a debug build without MAIL_SMTP_URL sends nothing at all). Exits 1 unless the
# confirmation for this run's own recipient arrives.
set -euo pipefail
cd "$(dirname "$0")/.."
WS="$(cd ../.. && pwd)"
TS="$WS/scripts/throwaway-services.sh"

TO="mail-smoke-$(date +%s)-$$@example.test"
SMOKE="khaynjo-mail-smoke-$$"
PID=""
trap 'if [[ -n "$PID" ]]; then kill "$PID" 2>/dev/null || true; fi; "$TS" stop "$SMOKE"; "$TS" stop "$SMOKE-mail"' EXIT
DATABASE_URL="$("$TS" postgres "$SMOKE" khaynjo khaynjo_cloud)"
export DATABASE_URL
MP="$("$TS" mailpit "$SMOKE-mail")"
read -r SMTP_PORT UI_PORT <<< "$MP"

export FIREBASE_PROJECT_ID='khaynjo-2b2a2'
export HOST=127.0.0.1
export PORT="${SMOKE_PORT:-18090}"
export DEV_AUTH_BYPASS=1
export BILLING_ENABLED=1
export BILLING_MODE=sandbox
export BILLING_DEFAULT_PROVIDER=mock
export BILLING_ALLOW_MOCK=1
export BILLING_SUCCESS_URL='http://127.0.0.1:8012/account?billing=success'
export BILLING_CANCEL_URL='http://127.0.0.1:8012/account?billing=cancel'
export PUBLIC_API_BASE="http://127.0.0.1:${PORT}"
export MAIL_ENABLED=1
export MAIL_FROM="noreply@khaynjo.com"
export MAIL_PRODUCT_NAME=Khaynjo
export MAIL_BRAND_NAME=Kumkaj
export MAIL_COMPANY_NAME='GOTIGIN SOFTWARE & HARDWARE PRIVATE LIMITED'
export MAIL_ACCOUNT_URL='http://127.0.0.1:8012/account'
export MAIL_SHOP_URL='http://127.0.0.1:8012/shop'
export MAIL_SMTP_URL="smtp://127.0.0.1:$SMTP_PORT"
unset AWS_PROFILE AWS_ACCESS_KEY_ID AWS_SECRET_ACCESS_KEY AWS_SESSION_TOKEN
export RUST_LOG=info

cargo build -q
if (exec 3<>"/dev/tcp/127.0.0.1/$PORT") 2>/dev/null; then
  echo "port $PORT is in use — set SMOKE_PORT=<free port>" >&2
  exit 1
fi
LOG="$(mktemp -t khaynjo-cloud-mail-smoke.XXXXXX.log)"
./target/debug/khaynjo-cloud > "$LOG" 2>&1 &
PID=$!

for _ in $(seq 1 60); do
  if curl -sf "http://127.0.0.1:${PORT}/healthz" | grep -q '"ok":true'; then
    break
  fi
  if ! kill -0 "$PID" 2>/dev/null; then
    echo "API exited early:"; cat "$LOG"; exit 1
  fi
  sleep 0.25
done

UID_SMOKE="mail-smoke-$(date +%s)-$$"
AUTH=(-H "Authorization: Bearer dev:${UID_SMOKE}:${TO}" -H 'Content-Type: application/json')

curl -sf "${AUTH[@]}" "http://127.0.0.1:${PORT}/v1/me" >/dev/null
CID=$(curl -sf "${AUTH[@]}" -d '{"plan_id":"steady","provider":"mock"}' \
  "http://127.0.0.1:${PORT}/v1/billing/checkout" | jq -r .checkout_id)
DONE=$(curl -sf "${AUTH[@]}" -d "{\"checkout_id\":\"${CID}\"}" \
  "http://127.0.0.1:${PORT}/v1/billing/sandbox/complete")
echo "$DONE" | jq -e '.ok or .plan_id=="steady" or .plan_id' >/dev/null && echo "activated $DONE"

echo "--- mail log lines ---"
grep -E 'plan confirmation|SMTP|SES|MAIL_|sent plan' "$LOG" || true
if grep -qE 'email failed|SMTP send failed' "$LOG"; then
  echo "FAIL: the API could not send the confirmation (see above)" >&2
  exit 1
fi
for _ in $(seq 1 40); do
  if curl -sf "http://127.0.0.1:$UI_PORT/api/v1/search?query=to:${TO}" | jq -e '.messages_count >= 1' >/dev/null 2>&1; then
    echo "OK mail in Mailpit for ${TO}"
    echo "OK local mail smoke finished (throwaway Mailpit, not SES)"
    exit 0
  fi
  sleep 0.25
done
echo "FAIL: no confirmation for ${TO} reached Mailpit" >&2
exit 1
