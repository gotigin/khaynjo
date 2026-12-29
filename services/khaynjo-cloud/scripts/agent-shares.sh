#!/usr/bin/env bash
# Support's tool for sales agents' shares: the 10% (or the agent's own rate)
# of a shop's first cloud year. Every command calls the cloud's ops routes.
#
#   ./scripts/agent-shares.sh list [unpaid|paid|void|all]
#        shares, newest first (default: unpaid). void = cancelled by a refund.
#   ./scripts/agent-shares.sh paid <entry_id> <bank|upi> <reference> [--on YYYY-MM-DD] [--note "<note>"]
#        record that Gotigin paid this share to the agent (outside Khaynjo).
#        Only once; a cancelled share is refused. --on defaults to today (IST).
#   ./scripts/agent-shares.sh shop <shop id>
#        whether a shop's sales agent is recorded, can still be added by the
#        customer on the account page (until when), or needs Gotigin
#   ./scripts/agent-shares.sh add-late <shop id> <agent_id> "<note>"
#        add the sales agent a customer forgot at checkout, after the
#        customer's own window (SALES_AGENT_LATE_DAYS, 30 days of paying).
#        Only once the owner of Gotigin agreed: the note says who and why.
#
# A refunded year cancels its unpaid share by itself when support removes
# the shop's year (POST /v1/ops/entitlements/remove, docs/LIVE_BILLING.md);
# a share already paid stays and that answer lists it under
# agent_share_already_paid.
#
# Env:
#   KHAYNJO_CLOUD_API   default https://api.khaynjo.com
#   KHAYNJO_OPS_TOKEN   required (live: SSM /khaynjo-cloud/live/KHAYNJO_OPS_TOKEN)
# Needs curl and jq. Amounts in the answers are in paise (₹1 = 100 paise).
set -euo pipefail

API="${KHAYNJO_CLOUD_API:-https://api.khaynjo.com}"
usage() { sed -n '2,25p' "$0"; exit 2; }
[[ $# -ge 1 ]] || usage
[[ "$1" == "-h" || "$1" == "--help" ]] && usage
: "${KHAYNJO_OPS_TOKEN:?set KHAYNJO_OPS_TOKEN}"
command -v jq >/dev/null || { echo "error: needs jq" >&2; exit 1; }

call() { # method path [json]
  local method="$1" path="$2" body="${3:-}" out code
  out="$(mktemp)"
  if [[ -n "$body" ]]; then
    code="$(curl -sS -o "$out" -w '%{http_code}' -X "$method" "$API$path" \
      -H "X-Ops-Token: $KHAYNJO_OPS_TOKEN" -H "Content-Type: application/json" -d "$body")"
  else
    code="$(curl -sS -o "$out" -w '%{http_code}' -X "$method" "$API$path" \
      -H "X-Ops-Token: $KHAYNJO_OPS_TOKEN")"
  fi
  jq . "$out" 2>/dev/null || cat "$out"
  rm -f "$out"
  [[ "$code" == 2* ]] || { echo "error: HTTP $code" >&2; exit 1; }
}

enc() { printf '%s' "$1" | jq -sRr @uri; }

cmd="$1"; shift
case "$cmd" in
  list)
    call GET "/v1/ops/commissions?limit=500&status=$(enc "${1:-unpaid}")" ;;
  paid)
    [[ $# -ge 3 ]] || usage
    entry="$1" method="$2" ref="$3"; shift 3
    on="$(TZ=Asia/Kolkata date +%F)" note=""
    while [[ $# -gt 0 ]]; do
      case "$1" in
        --on) on="${2:?--on needs YYYY-MM-DD}"; shift 2 ;;
        --note) note="${2:?--note needs text}"; shift 2 ;;
        *) echo "unknown arg: $1" >&2; usage ;;
      esac
    done
    [[ "$method" == bank || "$method" == upi ]] || { echo "error: method is bank or upi" >&2; exit 2; }
    [[ "$on" =~ ^[0-9]{4}-[0-9]{2}-[0-9]{2}$ ]] || { echo "error: --on is YYYY-MM-DD" >&2; exit 2; }
    call POST "/v1/ops/commissions/$(enc "$entry")/paid" \
      "$(jq -n --arg d "$on" --arg m "$method" --arg r "$ref" --arg n "$note" '{paid_on:$d, method:$m, reference:$r, note:$n}')" ;;
  shop)
    [[ $# -ge 1 ]] || usage
    call GET "/v1/ops/commissions/late?books_id=$(enc "$1")" ;;
  add-late)
    [[ $# -ge 3 ]] || usage
    call POST "/v1/ops/commissions/late" \
      "$(jq -n --arg b "$1" --arg a "$2" --arg n "$3" '{books_id:$b, agent_id:$a, note:$n}')" ;;
  *) echo "unknown command: $cmd" >&2; usage ;;
esac
