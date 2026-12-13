#!/usr/bin/env bash
# Shop smoke — the per-shop contract of the Khaynjo cloud API, asked over HTTP
# with curl: who may touch a shop, what a shop's own entitlement opens and
# closes, mock checkout, the diary.
#
# It tests an API that is ALREADY RUNNING at $BASE. It starts nothing, stops
# nothing, kills nothing, and writes only inside $SMOKE_DIR.
#
#   BASE       required: http://127.0.0.1:<port> or http://localhost:<port>.
#              Any other host is refused.
#   SMOKE_DIR  where this run keeps every answer. Default: a new directory
#              under <workspace>/target/khaynjo-cloud-smoke.
#   PSQL       optional: a command prefix that runs psql against the API's
#              database; the script appends  -c '<one statement>'. Example:
#                docker exec -i kh-wave-pg psql -U postgres -h 127.0.0.1 -d <db> -qtA
#              With it the script moves the end of ONE smoke shop's term to
#              walk the windows after it (grace, retrieve-only, ended),
#              revokes one of that shop's devices (no route revokes) and
#              reads two checkout rows. Without it those checks print SKIP.
#
# Sign-in is the dev token ("Authorization: Bearer dev:<uid>:<email>"), so the
# API must be a DEBUG build started with DEV_AUTH_BYPASS=1; payment is the mock
# provider (BILLING_ENABLED=1 BILLING_MODE=sandbox BILLING_ALLOW_MOCK=1). No
# real token and no payment gateway is involved: a pass proves this harness
# only. Never point it at a hosted API or a database that matters.
#
# Every run makes two new accounts (A, B) and three new shops (A1, A2, A3 of
# account A) and leaves their rows behind.
#
# Each check prints one line — PASS / FAIL / SKIP, what was expected, what came
# back. Exit 0 only when no check failed; the last line is then
#   SHOP SMOKE PASSED (mock billing + dev tokens — proves this harness only)
set -uo pipefail

for tool in curl jq; do
  command -v "$tool" >/dev/null 2>&1 || { echo "shop-smoke: $tool is needed" >&2; exit 2; }
done

BASE="${BASE:-}"
while [[ "$BASE" == */ ]]; do BASE="${BASE%/}"; done
if [[ -z "$BASE" ]]; then
  echo "shop-smoke: set BASE to the running API, e.g. BASE=http://127.0.0.1:18080" >&2
  exit 2
fi
if [[ ! "$BASE" =~ ^https?://(127\.0\.0\.1|localhost)(:[0-9]{1,5})?$ ]]; then
  echo "shop-smoke: BASE must be http://127.0.0.1[:port] or http://localhost[:port] — refusing \"$BASE\"" >&2
  exit 2
fi
PSQL="${PSQL:-}"

RUN="$(date +%Y%m%d-%H%M%S)-$$"
if [[ -z "${SMOKE_DIR:-}" ]]; then
  WORKSPACE="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)"
  SMOKE_DIR="$WORKSPACE/target/khaynjo-cloud-smoke/$RUN"
fi
mkdir -p "$SMOKE_DIR" || { echo "shop-smoke: cannot make $SMOKE_DIR" >&2; exit 2; }

new_uuid() {
  if [[ -r /proc/sys/kernel/random/uuid ]]; then
    cat /proc/sys/kernel/random/uuid
  else
    uuidgen | tr 'A-Z' 'a-z'
  fi
}

# ---------------------------------------------------------------- reporting

PASSED=0
FAILED=0
SKIPPED=0
LAST_OK=1

pass() {
  PASSED=$((PASSED + 1))
  LAST_OK=1
  printf 'PASS  %s — expected %s; got %s\n' "$1" "$2" "$3"
}

fail() {
  FAILED=$((FAILED + 1))
  LAST_OK=0
  printf 'FAIL  %s — expected %s; got %s\n' "$1" "$2" "$3"
}

skip() {
  SKIPPED=$((SKIPPED + 1))
  printf 'SKIP  %s — %s\n' "$1" "$2"
}

# skip_each <why> <what>…
skip_each() {
  local why="$1" what
  shift
  for what in "$@"; do skip "$what" "$why"; done
}

finish() {
  echo "checks: $PASSED passed, $FAILED failed, $SKIPPED skipped — answers kept in $SMOKE_DIR"
  if ((FAILED > 0)); then
    echo "SHOP SMOKE FAILED"
    exit 1
  fi
  echo "SHOP SMOKE PASSED (mock billing + dev tokens — proves this harness only)"
  exit 0
}

# The check just made is one everything after it stands on.
needed() {
  if ((LAST_OK == 0)); then
    echo "STOP  $1 — the remaining checks were not run"
    finish
  fi
}

# ---------------------------------------------------------------- asking

STATUS=000
BODY=""
CALLS=0

# call <token or ""> <method> <path> [json body] → STATUS and BODY.
call() {
  local token="$1" method="$2" path="$3" body="${4-}"
  CALLS=$((CALLS + 1))
  local out
  out="$SMOKE_DIR/$(printf '%03d' "$CALLS").answer"
  local args=(-sS --noproxy '*' --max-time 30 -o "$out" -w '%{http_code}' -X "$method")
  [[ -n "$token" ]] && args+=(-H "Authorization: Bearer $token")
  [[ -n "$body" ]] && args+=(-H 'Content-Type: application/json' --data-binary "$body")
  : >"$out"
  STATUS=$(curl "${args[@]}" "$BASE$path" 2>>"$SMOKE_DIR/curl.err") || STATUS=000
  BODY=$(cat "$out")
  printf '%03d %s %s as=%s body=%s -> %s\n' \
    "$CALLS" "$method" "$path" "${token:-nobody}" "${body:--}" "$STATUS" >>"$SMOKE_DIR/requests.log"
}

short_body() {
  printf '%s' "$BODY" | tr '\n' ' ' | cut -c1-300
}

# refused <what> <status> <code>: the last answer is that refusal, in the
# contract's body — {"error": "<sentence>", "code": "<code>"} and nothing else.
refused() {
  local what="$1" want_status="$2" want_code="$3" shape
  shape=$(jq -r '
    if type == "object" and (keys | sort) == ["code", "error"]
       and (.error | type == "string" and length > 0)
    then .code else "not the refusal body" end' <<<"$BODY" 2>/dev/null) || shape="not JSON"
  if [[ "$STATUS" == "$want_status" && "$shape" == "$want_code" ]]; then
    pass "$what" "$want_status $want_code" "$STATUS $shape"
  else
    fail "$what" "$want_status $want_code" "$STATUS $(short_body)"
  fi
}

# answered <what> <status> <expected, in words> <jq test> <jq: what to show> [jq options…]
answered() {
  local what="$1" want_status="$2" words="$3" test="$4" show="$5"
  shift 5
  local got
  got=$(jq -c "$@" "$show" <<<"$BODY" 2>/dev/null) || got=$(short_body)
  if [[ "$STATUS" != "$want_status" ]]; then
    fail "$what" "$want_status, $words" "$STATUS $(short_body)"
  elif jq -e "$@" "$test" <<<"$BODY" >/dev/null 2>&1; then
    pass "$what" "$want_status, $words" "$STATUS $got"
  else
    fail "$what" "$want_status, $words" "$STATUS $got"
  fi
}

# same <what> <expected> <got>
same() {
  if [[ -n "$2" && "$2" == "$3" ]]; then pass "$1" "$2" "$3"; else fail "$1" "$2" "$3"; fi
}

# field <jq path>: one value of the last answer ("" when it is not there).
field() {
  jq -r "$1 // empty" <<<"$BODY" 2>/dev/null || true
}

# sql <one statement>: its output, through $PSQL.
sql() {
  local out
  # shellcheck disable=SC2086  # PSQL is a command prefix: split on purpose
  out=$($PSQL -c "$1" </dev/null 2>&1) || true
  printf '%s\n%s\n' "$1" "$out" >>"$SMOKE_DIR/psql.log"
  printf '%s' "$out"
}

# term_ended <what> <books_id> <days>: that shop's term ended <days> days ago.
term_ended() {
  local out
  out=$(sql "UPDATE shop_entitlements SET ends_at = now() - interval '$3 days' WHERE books_id = '$2' RETURNING books_id")
  if grep -qx "[[:space:]]*$2[[:space:]]*" <<<"$out"; then
    pass "$1" "one row moved" "one row moved"
  else
    fail "$1" "one row moved" "$(printf '%s' "$out" | tr '\n' ' ' | cut -c1-200)"
    return 1
  fi
}

# ---------------------------------------------------------------- this run

A_UID="smoke-a-$RUN"
B_UID="smoke-b-$RUN"
A="dev:$A_UID:$A_UID@example.test"
B="dev:$B_UID:$B_UID@example.test"

A1=$(new_uuid)
A2=$(new_uuid)
A3=$(new_uuid)
NOWHERE=$(new_uuid)
A1_NAME="Smoke Tea Stall $RUN"
A2_NAME="Smoke Bakery $RUN"
A3_NAME="Smoke Kiosk $RUN"

TILL1=$(new_uuid)   # A1's device
TILL1B=$(new_uuid)  # A1's device after its cloud copy was destroyed
TILL1C=$(new_uuid)  # A1's second device, which takes the lease of TILL1 once it is revoked
TILL2=$(new_uuid)   # A2's
TILL3=$(new_uuid)   # A3's
B_TILL=$(new_uuid)  # account B's
GHOST=$(new_uuid)   # never registered anywhere

EVENT=$(new_uuid)        # pushed to A1 and to A3
EVENT_AFTER=$(new_uuid)  # pushed to A1 after the destroy
EVENT_GRACE=$(new_uuid)  # pushed to A1 in its grace month
EVENT_LATE=$(new_uuid)   # refused in the retrieve-only month
PAYLOAD=$(jq -cn --arg run "$RUN" '{smoke: $run, total_paise: 12300}')

books() { printf '/v1/sync/books/%s%s' "$1" "${2-}"; }
device_body() { jq -cn --arg d "$1" '{device_id: $d, label: "smoke till"}'; }
push_body() {
  jq -cn --arg d "$1" --arg e "$2" --argjson p "$PAYLOAD" \
    '{device_id: $d, events: [{event_id: $e, event_type: "sale.finalize", schema_ver: 1, payload: $p}]}'
}
shop_body() { jq -cn --arg id "$1" --arg name "$2" '{books_id: $id, display_name: $name}'; }
complete_body() { jq -cn --arg id "$1" '{checkout_id: $id}'; }
# live_body <books_id> <quota_gb> <speed_mbps>
live_body() {
  jq -cn --arg id "$1" --argjson gb "$2" --argjson mbps "$3" \
    '{plan_id: "live_cloud", books_id: $id, quota_gb: $gb, speed_mbps: $mbps, provider: "mock"}'
}
support_body() { jq -cn --arg id "$1" '{plan_id: "support_only", books_id: $id, provider: "mock"}'; }

# One book of the list, and a term that ends about a year from now.
JQ_DEFS='
  def book($id): [.books[] | select(.books_id == $id)][0];
  def a_year_ahead:
    ((sub("\\.[0-9]+"; "") | sub("\\+00:00$"; "Z") | fromdateiso8601) - now) as $left
    | $left > 360 * 86400 and $left < 370 * 86400;
'
ENT_SHOW='{plan: .entitlement.plan_id, state: .entitlement.state, ends_at: .entitlement.ends_at, quota_gb: .entitlement.quota_gb, messaging_allowed}'

echo "=== khaynjo-cloud shop smoke — $BASE — run $RUN ==="

# ---------------------------------------------------------------- 1. the API is there, and signed-in only

call "" GET /healthz
if [[ "$STATUS" == 000 ]]; then
  fail "healthz" "200, ok" "no answer from $BASE ($(tr '\n' ' ' <"$SMOKE_DIR/curl.err" | cut -c1-200))"
  needed "no API answers at $BASE"
fi
answered "healthz" 200 "ok" '.ok == true' '{ok, billing_enabled, billing_mode}'
needed "the API at $BASE is not healthy"

call "" GET /v1/sync/books
refused "the shop list without a token" 401 unauthorized
call "" POST /v1/billing/checkout '{"plan_id":"live_cloud"}'
refused "checkout without a token" 401 unauthorized
call "not-a-token" GET /v1/me
refused "a token that is not one" 401 unauthorized

call "$A" GET /v1/me
answered "account A signs in with a dev token" 200 "an account id" \
  '(.account_id | length) > 0 and .product_code == "khaynjo"' '{account_id, username}'
needed "the API does not take dev tokens: it must be a debug build started with DEV_AUTH_BYPASS=1"
A_ACCOUNT=$(field .account_id)
call "$A" GET /v1/me
same "the same token again is the same account" "$A_ACCOUNT" "$(field .account_id)"
call "$A" GET /v1/me/subscription
answered "a new account starts on free" 200 "free, active, no live cloud" \
  '.plan_id == "free" and .status == "active" and .includes_live_cloud == false' '{plan_id, status, includes_live_cloud}'
call "$B" GET /v1/me
answered "account B signs in, and is another account" 200 "an account id that is not A's" \
  '(.account_id | length) > 0 and .account_id != $a' '{account_id, username}' --arg a "$A_ACCOUNT"
needed "two accounts are needed"

call "$A" GET /v1/billing/config
answered "billing is the sandbox mock" 200 "enabled, sandbox, mock among the providers" \
  '.enabled == true and .mode == "sandbox" and (.providers | index("mock")) != null' '{enabled, mode, providers}'
needed "the API must run mock billing: BILLING_ENABLED=1 BILLING_MODE=sandbox BILLING_ALLOW_MOCK=1"

call "$A" GET /v1/plans
answered "the offers on sale" 200 "live_cloud and support_only ready for checkout; no steady / swift / priority" \
  '([.[] | select(.checkout_ready) | .plan_id] | sort) == ["live_cloud", "support_only"]
   and ([.[].plan_id] | all(. != "steady" and . != "swift" and . != "priority"))' \
  '[.[] | {plan_id, checkout_ready}]'

call "$A" GET /v1/pricing
PRICE_20_3=$(jq -r '.floor_paise + 20 * .quota_paise_per_gb + 3 * .speed_paise_per_mbps + .support_paise' <<<"$BODY" 2>/dev/null) || PRICE_20_3=""
PRICE_MIN=$(field .min_live_total_paise)
PRICE_SUPPORT=$(field .support_paise)
answered "the pricing rules" 200 "floor, rates, support and the minimum total" \
  '[.floor_paise, .quota_paise_per_gb, .speed_paise_per_mbps, .support_paise, .min_live_total_paise] | all(type == "number" and . > 0)' \
  '{floor_paise, quota_paise_per_gb, speed_paise_per_mbps, support_paise, min_live_total_paise}'
needed "prices cannot be checked without the pricing rules"

# ---------------------------------------------------------------- 2. two accounts, A's shops

call "$A" POST /v1/sync/books "$(shop_body "$A1" "$A1_NAME")"
answered "A registers shop A1" 201 "created" '.created == true and .books_id == $id' '.' --arg id "$A1"
needed "shop A1 could not be registered"
call "$A" POST /v1/sync/books "$(shop_body "$A2" "$A2_NAME")"
answered "A registers shop A2" 201 "created" '.created == true and .books_id == $id' '.' --arg id "$A2"
needed "shop A2 could not be registered"
call "$A" POST /v1/sync/books "$(shop_body "$A1" "$A1_NAME")"
answered "registering A1 again makes no second shop" 200 "created false" \
  '.created == false and .books_id == $id' '.' --arg id "$A1"

call "$A" GET /v1/sync/books
answered "A's list: both shops, their names, nothing bought" 200 \
  "2 books, each with its name, entitlement null, messaging_allowed false" \
  "$JQ_DEFS"'(.books | length) == 2
   and (book($a1) | .display_name == $n1 and has("entitlement") and .entitlement == null and .messaging_allowed == false)
   and (book($a2) | .display_name == $n2 and has("entitlement") and .entitlement == null and .messaging_allowed == false)' \
  '[.books[] | {display_name, entitlement, messaging_allowed}]' \
  --arg a1 "$A1" --arg a2 "$A2" --arg n1 "$A1_NAME" --arg n2 "$A2_NAME"

call "$B" GET /v1/sync/books
answered "B's list has neither of A's shops" 200 "no book of A" \
  '[.books[].books_id] | (index($a1) == null and index($a2) == null)' '{books: (.books | length)}' \
  --arg a1 "$A1" --arg a2 "$A2"

# ---------------------------------------------------------------- 3. B cannot touch A1

call "$B" GET "$(books "$A1" /status)"
refused "B reads A1's status" 404 books_not_found
call "$B" POST "$(books "$A1" /devices)" "$(device_body "$B_TILL")"
refused "B registers a device on A1" 404 books_not_found
call "$B" POST "$(books "$A1" /lease)" "$(device_body "$B_TILL")"
refused "B takes A1's writer lease" 404 books_not_found
call "$B" POST "$(books "$A1" /push)" "$(push_body "$B_TILL" "$(new_uuid)")"
refused "B pushes to A1" 404 books_not_found
call "$B" GET "$(books "$A1" /pull)"
refused "B pulls from A1" 404 books_not_found
call "$B" GET "$(books "$A1" /fingerprint)"
refused "B reads A1's fingerprint" 404 books_not_found
call "$B" POST /v1/billing/checkout "$(live_body "$A1" 10 2.5)"
refused "B buys live cloud for A1" 400 books_other_account
call "$B" POST /v1/sync/books "$(shop_body "$A1" "Mine now")"
refused "B registers A1 as its own" 409 books_other_account
call "$B" DELETE "$(books "$A1")"
refused "B destroys A1's cloud copy" 404 books_not_found
call "$A" GET "$(books "$A1" /status)"
answered "after all that A1 is still A's, under its own name, with nothing bought" 200 \
  "A1's name, entitlement null" '.display_name == $n and has("entitlement") and .entitlement == null' \
  '{display_name, entitlement}' --arg n "$A1_NAME"

# ---------------------------------------------------------------- 4. checkout for one shop

# Made now and left unpaid: the stale checkout of section 6. (It cannot be
# made later — once A1 has live cloud, support for it is refused as included.)
call "$A" POST /v1/billing/checkout "$(support_body "$A1")"
answered "c1: a support-only checkout for A1, left unpaid" 200 "a mock checkout for support_only at the support price" \
  '.provider == "mock" and .plan_id == "support_only" and (.checkout_id | length) > 0 and .price_inr_paise == ($p | tonumber)' \
  '{plan_id, price_inr_paise, checkout: .checkout_id[:8]}' --arg p "$PRICE_SUPPORT"
C1=$(field .checkout_id)

call "$A" POST /v1/billing/checkout '{"plan_id":"live_cloud","provider":"mock"}'
refused "live cloud without a books_id" 400 books_id_required
call "$A" POST /v1/billing/checkout "$(live_body "$NOWHERE" 10 2.5)"
refused "live cloud for a shop that was never registered" 400 books_not_registered
call "$A" POST /v1/billing/checkout \
  "{\"plan_id\":\"live_cloud\",\"books_id\":\"$A1\",\"quota_gb\":10,\"speed_mbps\":1e19,\"provider\":\"mock\"}"
refused "live cloud at 1e19 Mbps" 400 price_out_of_range

call "$A" POST /v1/billing/checkout "$(live_body "$A1" 20 3.0)"
answered "a live-cloud checkout for A1 (20 GB, 3 Mbps)" 200 \
  "a mock checkout, price $PRICE_20_3 paise (floor + 20 GB + 3 Mbps + support), no credit" \
  '.provider == "mock" and .plan_id == "live_cloud" and (.checkout_id | length) > 0
   and .price_inr_paise == ($p | tonumber) and .quota_gb == 20 and .speed_mbps == 3 and .support_credit_paise == 0' \
  '{plan_id, price_inr_paise, quota_gb, speed_mbps, support_credit_paise, checkout: .checkout_id[:8]}' --arg p "$PRICE_20_3"
needed "A1's checkout could not be started"
C0=$(field .checkout_id)

call "$A" GET "$(books "$A1" /status)"
answered "the checkout is pending: A1 is entitled to nothing yet" 200 "entitlement null" \
  'has("entitlement") and .entitlement == null and .messaging_allowed == false' '{entitlement, messaging_allowed}'
WHAT="the checkout's row says pending"
if [[ -n "$PSQL" ]]; then
  same "$WHAT" "pending" "$(sql "SELECT status FROM billing_checkouts WHERE checkout_id = '$C0'" | tr -d '[:space:]')"
else
  skip "$WHAT" "PSQL is not set (the row is read from the database)"
fi

call "$A" POST /v1/billing/sandbox/complete "$(complete_body "$C0")"
answered "sandbox/complete activates it" 200 "ok, live_cloud, active, outcome activated" \
  '.ok == true and .plan_id == "live_cloud" and .status == "active" and .outcome == "activated"' \
  '{ok, plan_id, status, ends_at, outcome}'
call "$A" GET "$(books "$A1" /status)"
answered "A1 is live: its own entitlement, a year ahead" 200 \
  "live_cloud, state live, 20 GB, 3 Mbps, ends in about a year, messaging_allowed true" \
  "$JQ_DEFS"'.entitlement | .plan_id == "live_cloud" and .includes_live_cloud == true and .includes_support == true
   and .state == "live" and .quota_gb == 20 and .speed_mbps == 3 and (.ends_at | a_year_ahead)' "$ENT_SHOW"
needed "A1 did not become live"
A1_ENDS=$(field .entitlement.ends_at)

call "$A" POST /v1/billing/sandbox/complete "$(complete_body "$C0")"
answered "completing the same checkout again is accepted" 200 "ok, outcome already_active" \
  '.ok == true and .outcome == "already_active"' '{ok, plan_id, status, ends_at, outcome}'
call "$A" GET "$(books "$A1" /status)"
same "…and changes nothing: A1 ends when it did" "$A1_ENDS" "$(field .entitlement.ends_at)"

# ---------------------------------------------------------------- 5. the paid shop syncs, the unpaid one does not

call "$A" POST "$(books "$A1" /devices)" "$(device_body "$TILL1")"
answered "A1: register a device" 200 "ok" '.ok == true and .device_id == $d and .books_id == $b' '.' \
  --arg d "$TILL1" --arg b "$A1"
call "$A" POST "$(books "$A1" /lease)" "$(device_body "$TILL1")"
answered "A1: the writer lease" 200 "held by that device, not stolen" \
  '.ok == true and .holder_device_id == $d and .stolen == false' '.' --arg d "$TILL1"
call "$A" POST "$(books "$A1" /push)" "$(push_body "$TILL1" "$EVENT")"
answered "A1: push one event" 200 "accepted 1, duplicates 0, quarantined 0" \
  '.accepted == 1 and .duplicates == 0 and .quarantined == 0 and .head_seq >= 1' '.'
call "$A" GET "$(books "$A1" "/pull?after_seq=0")"
answered "A1: pull gives the event back" 200 "1 event: that id, that payload, that device" \
  '(.events | length) == 1 and .events[0].event_id == $e and .events[0].payload == $p
   and .events[0].device_id == $d and .events[0].event_type == "sale.finalize" and .has_more == false' \
  '{events: [.events[] | {event_id, event_type, payload}], has_more}' \
  --arg e "$EVENT" --arg d "$TILL1" --argjson p "$PAYLOAD"
call "$A" GET "$(books "$A1" /fingerprint)"
answered "A1: fingerprint has data" 200 "has_data true, 1 event, the head is that event" \
  '.has_data == true and .event_count == 1 and .head_event_id == $e' '.' --arg e "$EVENT"

call "$A" POST "$(books "$A2" /devices)" "$(device_body "$TILL2")"
answered "A2 (unpaid): registering a device stays open" 200 "ok" '.ok == true' '.'
call "$A" POST "$(books "$A2" /lease)" "$(device_body "$TILL2")"
refused "A2 (unpaid): the writer lease" 402 no_entitlement
call "$A" GET "$(books "$A2" /fingerprint)"
refused "A2 (unpaid): fingerprint" 402 no_entitlement

call "$A" GET /v1/sync/books
answered "the list: A1 live with messaging, A2 with nothing" 200 \
  "A1 state live + messaging_allowed true; A2 entitlement null" \
  "$JQ_DEFS"'(book($a1) | .entitlement.state == "live" and .entitlement.plan_id == "live_cloud" and .messaging_allowed == true)
   and (book($a2) | has("entitlement") and .entitlement == null and .messaging_allowed == false)' \
  '[.books[] | {display_name, state: .entitlement.state, messaging_allowed}]' --arg a1 "$A1" --arg a2 "$A2"

call "$A" POST "$(books "$A1" /lease)" "$(device_body "$GHOST")"
refused "A1: the lease for a device that never registered" 400 device_not_registered

# ---------------------------------------------------------------- 6. a stale checkout

call "$A" POST /v1/billing/checkout "$(support_body "$A1")"
refused "support-only for A1 now that its live cloud includes support" 400 support_included

call "$A" POST /v1/billing/checkout "$(live_body "$A1" 10 2.5)"
answered "c2: a second live-cloud checkout for A1 (10 GB, 2.5 Mbps), made after c1" 200 \
  "a mock checkout at the minimum, $PRICE_MIN paise" \
  '.plan_id == "live_cloud" and (.checkout_id | length) > 0 and .price_inr_paise == ($p | tonumber)' \
  '{plan_id, price_inr_paise, quota_gb, speed_mbps, checkout: .checkout_id[:8]}' --arg p "$PRICE_MIN"
C2=$(field .checkout_id)
call "$A" POST /v1/billing/sandbox/complete "$(complete_body "$C2")"
answered "c2 is paid" 200 "ok, live_cloud, outcome activated" \
  '.ok == true and .plan_id == "live_cloud" and .outcome == "activated"' '{ok, plan_id, status, outcome}'
call "$A" GET "$(books "$A1" /status)"
answered "A1 now runs on c2" 200 "live_cloud, state live, 10 GB" \
  '.entitlement | .plan_id == "live_cloud" and .state == "live" and .quota_gb == 10 and .speed_mbps == 2.5' "$ENT_SHOW"
A1_ENDS=$(field .entitlement.ends_at)

call "$A" POST /v1/billing/sandbox/complete "$(complete_body "$C1")"
answered "c1 (older, support-only) is paid afterwards" 200 "accepted, outcome superseded (paid, nothing changed)" \
  '.ok == true and .outcome == "superseded"' '{ok, plan_id, status, outcome}'
WHAT="c1's row says superseded (a person owes a credit or a refund)"
if [[ -n "$PSQL" ]]; then
  same "$WHAT" "superseded" "$(sql "SELECT status FROM billing_checkouts WHERE checkout_id = '$C1'" | tr -d '[:space:]')"
else
  skip "$WHAT" "PSQL is not set (the row is read from the database)"
fi
call "$A" POST /v1/billing/sandbox/complete "$(complete_body "$C1")"
answered "…and paid again: superseded again" 200 "ok, outcome superseded" \
  '.ok == true and .outcome == "superseded"' '{ok, plan_id, status, outcome}'
call "$A" GET "$(books "$A1" /status)"
answered "A1 is still live cloud: the older checkout replaced nothing" 200 \
  "live_cloud, state live, 10 GB, the same end, messaging_allowed true" \
  '.messaging_allowed == true and (.entitlement | .plan_id == "live_cloud" and .includes_live_cloud == true
   and .state == "live" and .quota_gb == 10 and .ends_at == $ends)' "$ENT_SHOW" --arg ends "$A1_ENDS"
call "$A" POST "$(books "$A1" /lease)" "$(device_body "$TILL1")"
answered "…and A1 still syncs" 200 "the lease, held" '.ok == true' '{ok, holder_device_id}'

# ---------------------------------------------------------------- 7. support only is not live sync

call "$A" POST /v1/billing/checkout "$(support_body "$A2")"
answered "a support-only checkout for A2" 200 "a mock checkout at the support price, $PRICE_SUPPORT paise" \
  '.plan_id == "support_only" and (.checkout_id | length) > 0 and .price_inr_paise == ($p | tonumber)' \
  '{plan_id, price_inr_paise, checkout: .checkout_id[:8]}' --arg p "$PRICE_SUPPORT"
CS=$(field .checkout_id)
call "$A" POST /v1/billing/sandbox/complete "$(complete_body "$CS")"
answered "…is paid" 200 "ok, outcome activated" '.ok == true and .outcome == "activated"' '{ok, plan_id, status, outcome}'
call "$A" GET "$(books "$A2" /pull)"
refused "A2 (support only): pull" 403 no_live_sync
call "$A" POST "$(books "$A2" /push)" "$(push_body "$TILL2" "$(new_uuid)")"
refused "A2 (support only): push" 403 no_live_sync
call "$A" POST "$(books "$A2" /lease)" "$(device_body "$TILL2")"
refused "A2 (support only): the writer lease" 403 no_live_sync
call "$A" GET "$(books "$A2" /fingerprint)"
refused "A2 (support only): fingerprint" 403 no_live_sync
call "$A" GET "$(books "$A2" /status)"
answered "A2 reads its support-only term, and no messaging" 200 \
  "support_only, no live cloud, state live, messaging_allowed false" \
  '.messaging_allowed == false and (.entitlement | .plan_id == "support_only" and .includes_live_cloud == false
   and .includes_support == true and .state == "live")' "$ENT_SHOW"
call "$A" GET "$(books "$A1" /status)"
answered "A2's purchase did not touch A1" 200 "live_cloud, the same end" \
  '.entitlement | .plan_id == "live_cloud" and .state == "live" and .ends_at == $ends' "$ENT_SHOW" --arg ends "$A1_ENDS"

# ---------------------------------------------------------------- 8. one event id, two shops

call "$A" POST /v1/sync/books "$(shop_body "$A3" "$A3_NAME")"
answered "A registers a third shop, A3" 201 "created" '.created == true' '.'
call "$A" POST /v1/billing/checkout "$(live_body "$A3" 10 2.5)"
answered "a live-cloud checkout for A3" 200 \
  "the full minimum, $PRICE_MIN paise — A2's support year is not credited to A3" \
  '.plan_id == "live_cloud" and .price_inr_paise == ($p | tonumber) and .support_credit_paise == 0' \
  '{plan_id, price_inr_paise, support_credit_paise, checkout: .checkout_id[:8]}' --arg p "$PRICE_MIN"
C3=$(field .checkout_id)
call "$A" POST /v1/billing/sandbox/complete "$(complete_body "$C3")"
answered "…is paid" 200 "ok, outcome activated" '.ok == true and .outcome == "activated"' '{ok, plan_id, status, outcome}'
call "$A" POST "$(books "$A3" /devices)" "$(device_body "$TILL3")"
answered "A3: register a device" 200 "ok" '.ok == true' '.'
call "$A" POST "$(books "$A3" /push)" "$(push_body "$TILL3" "$EVENT")"
answered "A3: push the event id A1 already holds" 200 "accepted 1, duplicates 0 (an event id is per shop)" \
  '.accepted == 1 and .duplicates == 0 and .quarantined == 0' '.'
call "$A" POST "$(books "$A1" /push)" "$(push_body "$TILL1" "$EVENT")"
answered "A1: push that event again" 200 "accepted 0, duplicates 1" \
  '.accepted == 0 and .duplicates == 1 and .quarantined == 0' '.'
call "$A" GET /v1/sync/books
answered "the list: three shops, each on what was bought for it" 200 \
  "A1 live_cloud, A2 support_only, A3 live_cloud" \
  "$JQ_DEFS"'(.books | length) == 3 and (book($a1) | .entitlement.plan_id == "live_cloud" and .messaging_allowed == true)
   and (book($a2) | .entitlement.plan_id == "support_only" and .messaging_allowed == false)
   and (book($a3) | .entitlement.plan_id == "live_cloud" and .entitlement.state == "live" and .messaging_allowed == true)' \
  '[.books[] | {display_name, plan: .entitlement.plan_id, state: .entitlement.state, event_count, messaging_allowed}]' \
  --arg a1 "$A1" --arg a2 "$A2" --arg a3 "$A3"

# ---------------------------------------------------------------- 8b. a revoked device (needs PSQL)

# No route revokes a device: a person does it in the database. TILL1 holds
# A1's writer lease (its push just now renewed it).
W_REVOKED=("A1: TILL1 holds the writer lease" "A1: TILL1 is revoked (database)"
  "A1: the lease for the revoked device, even stealing" "A1: a push from the revoked device"
  "A1: a second device registers" "A1: the revoked device's lease stops no one — the second device takes it, no steal")
if [[ -z "$PSQL" ]]; then
  skip_each "PSQL is not set (a device is revoked in the database)" "${W_REVOKED[@]}"
else
  call "$A" GET "$(books "$A1" /status)"
  answered "${W_REVOKED[0]}" 200 "the lease is TILL1's and has not run out" \
    '.lease.device_id == $d
     and ((.lease.expires_at | sub("\\.[0-9]+"; "") | sub("\\+00:00$"; "Z") | fromdateiso8601) > now)' \
    '.lease' --arg d "$TILL1"
  out=$(sql "UPDATE devices SET revoked_at = now() WHERE books_id = '$A1' AND device_id = '$TILL1' RETURNING device_id")
  if grep -qx "[[:space:]]*$TILL1[[:space:]]*" <<<"$out"; then
    pass "${W_REVOKED[1]}" "one row revoked" "one row revoked"
  else
    fail "${W_REVOKED[1]}" "one row revoked" "$(printf '%s' "$out" | tr '\n' ' ' | cut -c1-200)"
  fi
  call "$A" POST "$(books "$A1" /lease)" "$(jq -cn --arg d "$TILL1" '{device_id: $d, steal: true}')"
  refused "${W_REVOKED[2]}" 403 device_revoked
  call "$A" POST "$(books "$A1" /push)" "$(push_body "$TILL1" "$(new_uuid)")"
  refused "${W_REVOKED[3]}" 403 device_revoked
  call "$A" POST "$(books "$A1" /devices)" "$(device_body "$TILL1C")"
  answered "${W_REVOKED[4]}" 200 "ok" '.ok == true and .device_id == $d' '.' --arg d "$TILL1C"
  call "$A" POST "$(books "$A1" /lease)" "$(device_body "$TILL1C")"
  answered "${W_REVOKED[5]}" 200 "held by the second device, not stolen" \
    '.ok == true and .holder_device_id == $d and .stolen == false' '.' --arg d "$TILL1C"
fi

# ---------------------------------------------------------------- 9. destroying the cloud copy keeps the shop and its term

call "$A" DELETE "$(books "$A1")"
answered "A destroys A1's cloud copy" 200 "destroyed" '.ok == true and .destroyed == true' '.'
call "$A" GET "$(books "$A1" /status)"
answered "A1 keeps its name and its entitlement; the diary is empty" 200 \
  "A1's name, live_cloud, state live, the same end, no data" \
  '.display_name == $n and .has_data == false and .event_count == 0 and .lease == null
   and (.entitlement | .plan_id == "live_cloud" and .state == "live" and .ends_at == $ends)' \
  '{display_name, has_data, event_count, plan: .entitlement.plan_id, state: .entitlement.state, ends_at: .entitlement.ends_at}' \
  --arg n "$A1_NAME" --arg ends "$A1_ENDS"
call "$A" GET "$(books "$A1" /fingerprint)"
answered "A1: fingerprint says no data" 200 "has_data false, 0 events" \
  '.has_data == false and .event_count == 0 and .head_event_id == null' '.'
call "$A" POST "$(books "$A1" /devices)" "$(device_body "$TILL1B")"
answered "A1: a new device registers" 200 "ok" '.ok == true and .device_id == $d' '.' --arg d "$TILL1B"
WHAT="A1: the revoked device stays revoked after the destroy"
if [[ -n "$PSQL" ]]; then
  call "$A" POST "$(books "$A1" /devices)" "$(device_body "$TILL1")"
  refused "$WHAT" 403 device_revoked
else
  skip "$WHAT" "PSQL is not set (no device was revoked)"
fi
call "$A" POST "$(books "$A1" /push)" "$(push_body "$TILL1B" "$EVENT_AFTER")"
answered "A1: …and pushes" 200 "accepted 1" '.accepted == 1 and .duplicates == 0 and .quarantined == 0' '.'
call "$A" GET "$(books "$A1" "/pull?after_seq=0")"
answered "A1: pull gives only the new event" 200 "1 event, the new one" \
  '(.events | length) == 1 and .events[0].event_id == $e' '{events: [.events[] | {event_id, device_id}]}' \
  --arg e "$EVENT_AFTER"
call "$A" GET "$(books "$A3" /fingerprint)"
answered "A3 still holds its own copy" 200 "has_data true, 1 event" \
  '.has_data == true and .event_count == 1 and .head_event_id == $e' '.' --arg e "$EVENT"

# ---------------------------------------------------------------- 10. after the term (needs PSQL)

# Each window: the move in the database first, then what the API does with it.
W_GRACE=("A1's term ended 10 days ago (database)" "A1 in grace: push" "A1 in grace: what it reads")
W_RETRIEVE=("A1's term ended 45 days ago (database)" "A1 retrieve-only: pull" "A1 retrieve-only: push"
  "A1 retrieve-only: the writer lease" "A1 retrieve-only: what it reads")
W_ENDED=("A1's term ended 70 days ago (database)" "A1 ended: pull" "A1 ended: what it reads")
W_SIBLING="A3 was not moved with A1"

if [[ -z "$PSQL" ]]; then
  skip_each "PSQL is not set (the end of the term is moved in the database)" \
    "${W_GRACE[@]}" "${W_RETRIEVE[@]}" "${W_ENDED[@]}" "$W_SIBLING"
else
  if term_ended "${W_GRACE[0]}" "$A1" 10; then
    call "$A" POST "$(books "$A1" /push)" "$(push_body "$TILL1B" "$EVENT_GRACE")"
    answered "${W_GRACE[1]}" 200 "accepted 1" '.accepted == 1 and .quarantined == 0' '.'
    call "$A" GET "$(books "$A1" /status)"
    answered "${W_GRACE[2]}" 200 "state grace, messaging_allowed true" \
      '.entitlement.state == "grace" and .messaging_allowed == true' "$ENT_SHOW"
  else
    skip_each "the term was not moved" "${W_GRACE[@]:1}"
  fi

  if term_ended "${W_RETRIEVE[0]}" "$A1" 45; then
    call "$A" GET "$(books "$A1" "/pull?after_seq=0")"
    answered "${W_RETRIEVE[1]}" 200 "what the shop pushed still comes" \
      'any(.events[]; .event_id == $e)' '{events: (.events | length), head_seq}' --arg e "$EVENT_AFTER"
    call "$A" POST "$(books "$A1" /push)" "$(push_body "$TILL1B" "$EVENT_LATE")"
    refused "${W_RETRIEVE[2]}" 402 retrieve_only
    call "$A" POST "$(books "$A1" /lease)" "$(device_body "$TILL1B")"
    refused "${W_RETRIEVE[3]}" 402 retrieve_only
    call "$A" GET "$(books "$A1" /status)"
    answered "${W_RETRIEVE[4]}" 200 "state retrieve_only, messaging_allowed false" \
      '.entitlement.state == "retrieve_only" and .messaging_allowed == false' "$ENT_SHOW"
  else
    skip_each "the term was not moved" "${W_RETRIEVE[@]:1}"
  fi

  if term_ended "${W_ENDED[0]}" "$A1" 70; then
    call "$A" GET "$(books "$A1" /pull)"
    refused "${W_ENDED[1]}" 402 ended
    call "$A" GET "$(books "$A1" /status)"
    answered "${W_ENDED[2]}" 200 "state ended, messaging_allowed false" \
      '.entitlement.state == "ended" and .messaging_allowed == false' "$ENT_SHOW"
  else
    skip_each "the term was not moved" "${W_ENDED[@]:1}"
  fi

  call "$A" GET "$(books "$A3" /status)"
  answered "$W_SIBLING" 200 "live_cloud, state live" \
    '.entitlement.plan_id == "live_cloud" and .entitlement.state == "live" and .messaging_allowed == true' "$ENT_SHOW"
fi

finish
