#!/usr/bin/env bash
# Support's tool for onsite agent jobs (setup, templates, onsite help).
# Every command calls the cloud's ops routes (/v1/ops/onsite/...).
#
#   ./scripts/onsite-jobs.sh list [due|open|<status>]   jobs (default: open)
#   ./scripts/onsite-jobs.sh show <ref>                  one job, its parts and events
#   ./scripts/onsite-jobs.sh approve <ref>               let the customer see and pay the quote
#   ./scripts/onsite-jobs.sh send-back <ref> <note>      ask the agent for a new quote
#   ./scripts/onsite-jobs.sh paid <ref> <part> <reference>       record a part paid to the agent
#   ./scripts/onsite-jobs.sh recovered <ref> <part> <reference>  record money got back from a no-show agent
#   ./scripts/onsite-jobs.sh resume <ref> <note>         close a complaint, the agent's parts go on
#   ./scripts/onsite-jobs.sh refund <ref> <note> [--no-show] [--adjustment adj_...]
#        refund the customer: only the agent's unpaid parts, or everything
#        with --no-show (the agent never came). --adjustment records a refund
#        already made by hand in Paddle's dashboard instead of asking Paddle.
#   ./scripts/onsite-jobs.sh agent-link <ref>            new private link for the agent (mailed to them)
#
# Env:
#   KHAYNJO_CLOUD_API   default https://api.khaynjo.com
#   KHAYNJO_OPS_TOKEN   required (live: SSM /khaynjo-cloud/live/KHAYNJO_OPS_TOKEN)
# Needs curl and jq. Amounts in the answers are in paise (₹1 = 100 paise).
set -euo pipefail

API="${KHAYNJO_CLOUD_API:-https://api.khaynjo.com}"
usage() { sed -n '2,20p' "$0"; exit 2; }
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

ref_of() { [[ -n "${1:-}" ]] || usage; printf '%s' "$1" | jq -sRr @uri; }

cmd="$1"; shift
case "$cmd" in
  list)
    call GET "/v1/ops/onsite/jobs?status=$(printf '%s' "${1:-open}" | jq -sRr @uri)" ;;
  show)
    call GET "/v1/ops/onsite/jobs/$(ref_of "${1:-}")" ;;
  approve)
    call POST "/v1/ops/onsite/jobs/$(ref_of "${1:-}")/approve" '{}' ;;
  send-back)
    [[ $# -ge 2 ]] || usage
    call POST "/v1/ops/onsite/jobs/$(ref_of "$1")/send-back" "$(jq -n --arg n "$2" '{note:$n}')" ;;
  paid|recovered)
    [[ $# -ge 3 ]] || usage
    [[ "$2" =~ ^[0-9]+$ ]] || { echo "error: part must be a number" >&2; exit 2; }
    call POST "/v1/ops/onsite/jobs/$(ref_of "$1")/payouts/$2/$cmd" "$(jq -n --arg r "$3" '{reference:$r}')" ;;
  resume)
    [[ $# -ge 2 ]] || usage
    call POST "/v1/ops/onsite/jobs/$(ref_of "$1")/resume" "$(jq -n --arg n "$2" '{note:$n}')" ;;
  refund)
    [[ $# -ge 2 ]] || usage
    ref="$1" note="$2"; shift 2
    no_show=false adj=""
    while [[ $# -gt 0 ]]; do
      case "$1" in
        --no-show) no_show=true; shift ;;
        --adjustment) adj="${2:?--adjustment needs adj_...}"; shift 2 ;;
        *) echo "unknown arg: $1" >&2; usage ;;
      esac
    done
    body="$(jq -n --arg n "$note" --argjson ns "$no_show" --arg a "$adj" \
      '{note:$n, no_show:$ns} + (if $a == "" then {} else {adjustment_id:$a} end)')"
    call POST "/v1/ops/onsite/jobs/$(ref_of "$ref")/refund" "$body" ;;
  agent-link)
    call POST "/v1/ops/onsite/jobs/$(ref_of "${1:-}")/agent-link" '{}' ;;
  *) echo "unknown command: $cmd" >&2; usage ;;
esac
