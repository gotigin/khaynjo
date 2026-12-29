#!/usr/bin/env bash
# Support's tool for onsite agent jobs (setup, templates, onsite help).
# Every command calls the cloud's ops routes (/v1/ops/onsite/...).
#
#   ./scripts/onsite-jobs.sh list [due|open|<status>]   jobs (default: open)
#   ./scripts/onsite-jobs.sh show <ref>                  one job, its parts and events
#   ./scripts/onsite-jobs.sh approve <ref> [plan] [--share <percent>]
#        let the customer see and pay the quote; a plan or a share here is
#        this job's own (else the agent's, else the default)
#   ./scripts/onsite-jobs.sh send-back <ref> <note>      ask the agent for a new quote
#   ./scripts/onsite-jobs.sh max <ref> <rupees> [note]   allow this job more than the usual
#        ₹10,000 before tax (only Gotigin can; 0 = back to the usual)
#   ./scripts/onsite-jobs.sh paid <ref> <part> <reference>       record a part paid to the agent
#   ./scripts/onsite-jobs.sh recovered <ref> <part> <reference>  record money got back from a no-show agent
#   ./scripts/onsite-jobs.sh resume <ref> <note>         close a complaint, the agent's parts go on
#   ./scripts/onsite-jobs.sh refund <ref> <note> [--no-show] [--adjustment adj_...]
#        refund the customer: only the agent's unpaid parts, or everything
#        with --no-show (the agent never came). --adjustment records a refund
#        already made by hand in Paddle's dashboard instead of asking Paddle.
#   ./scripts/onsite-jobs.sh agent-link <ref>            new private link for the agent (mailed to them)
#   ./scripts/onsite-jobs.sh reassign <ref> <agent_id> <note>
#        the agent did not come: the paid job goes to another agent at the
#        same price, and the first agent is paused (offer this before a refund)
#   ./scripts/onsite-jobs.sh pause <agent_id> <note> | unpause <agent_id>
#        an agent who is paused takes no new onsite jobs
#   ./scripts/onsite-jobs.sh plan <agent_id> [plan]
#        the payment plan agreed with this agent, for jobs approved from now
#        on; no plan = back to the default. A plan is parts like
#        50@running+20,50@running+45 (50% 20 days after the shop is running)
#        or 25@paid,75@running+30 (25% at payment); they add up to 100.
#   ./scripts/onsite-jobs.sh terms <agent_id> [--share <percent>] [--max <rupees>]
#        [--sales <percent>] [--reset share,max,sales] [--name "<name>"]
#        what is agreed with one agent, for what is agreed from now on:
#        Gotigin's share of their onsite jobs, the most their quote may be
#        before tax, their part of a shop's first cloud year. No option =
#        show them. Jobs already approved and purchases already made keep
#        theirs. (The payment days: `plan` above.) --name fixes the name
#        customers see; the agent id stays the same.
#   ./scripts/onsite-jobs.sh due <ref> <part> <now|2027-01-20T10:00:00+05:30> [note]
#        pay a part earlier or later, as agreed with the agent (an open
#        complaint still holds it)
#
# No refund happens by itself: every one is decided here, after speaking to
# both sides. `show` lists every step with its time (quote, approval,
# payment, confirmations, plan changes): the record for a payment dispute.
#
# Env:
#   KHAYNJO_CLOUD_API   default https://api.khaynjo.com
#   KHAYNJO_OPS_TOKEN   required (live: SSM /khaynjo-cloud/live/KHAYNJO_OPS_TOKEN)
# Needs curl and jq. Amounts in the answers are in paise (₹1 = 100 paise).
set -euo pipefail

API="${KHAYNJO_CLOUD_API:-https://api.khaynjo.com}"
usage() { sed -n '2,50p' "$0"; exit 2; }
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
    [[ $# -ge 1 ]] || usage
    ref="$1"; shift
    plan="" share=""
    while [[ $# -gt 0 ]]; do
      case "$1" in
        --share) share="${2:?--share needs a percent}"; shift 2 ;;
        *) plan="$1"; shift ;;
      esac
    done
    [[ -z "$share" || "$share" =~ ^[0-9]+(\.[0-9]+)?$ ]] || { echo "error: --share is a percent like 25" >&2; exit 2; }
    call POST "/v1/ops/onsite/jobs/$(ref_of "$ref")/approve" \
      "$(jq -n --arg p "$plan" --arg s "$share" '{plan:$p} + (if $s == "" then {} else {gotigin_share_percent:($s|tonumber)} end)')" ;;
  terms)
    [[ $# -ge 1 ]] || usage
    agent="$(ref_of "$1")"; shift
    [[ $# -eq 0 ]] && { call GET "/v1/ops/agents/$agent/terms"; exit 0; }
    share="" max="" sales="" reset="" name=""
    while [[ $# -gt 0 ]]; do
      case "$1" in
        --share) share="${2:?}"; shift 2 ;;
        --max) max="${2:?}"; shift 2 ;;
        --sales) sales="${2:?}"; shift 2 ;;
        --reset) reset="${2:?}"; shift 2 ;;
        --name) name="${2:?}"; shift 2 ;;
        *) echo "unknown arg: $1" >&2; usage ;;
      esac
    done
    for v in "$share" "$sales"; do
      [[ -z "$v" || "$v" =~ ^[0-9]+(\.[0-9]+)?$ ]] || { echo "error: a percent is a number like 25" >&2; exit 2; }
    done
    [[ -z "$max" || "$max" =~ ^[0-9]+$ ]] || { echo "error: --max is whole rupees" >&2; exit 2; }
    call POST "/v1/ops/agents/$agent/terms" "$(jq -n --arg s "$share" --arg m "$max" --arg l "$sales" --arg r "$reset" --arg nm "$name" '
      (if $s == "" then {} else {gotigin_share_percent:($s|tonumber)} end)
      + (if $m == "" then {} else {max_inr:($m|tonumber)} end)
      + (if $l == "" then {} else {sales_percent:($l|tonumber)} end)
      + (if $nm == "" then {} else {display_name:$nm} end)
      + {reset: ($r | split(",") | map(select(. != "")))}')" ;;
  max)
    [[ $# -ge 2 && "$2" =~ ^[0-9]+$ ]] || usage
    call POST "/v1/ops/onsite/jobs/$(ref_of "$1")/max" "$(jq -n --argjson m "$2" --arg n "${3:-}" '{max_inr:$m,note:$n}')" ;;
  plan)
    [[ $# -ge 1 ]] || usage
    call POST "/v1/ops/onsite/agents/$1/plan" "$(jq -n --arg p "${2:-}" '{plan:$p}')" ;;
  due)
    [[ $# -ge 3 ]] || usage
    [[ "$2" =~ ^[0-9]+$ ]] || { echo "error: part must be a number" >&2; exit 2; }
    call POST "/v1/ops/onsite/jobs/$(ref_of "$1")/payouts/$2/due" "$(jq -n --arg d "$3" --arg n "${4:-}" '{due_at:$d,note:$n}')" ;;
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
  reassign)
    [[ $# -ge 3 ]] || usage
    call POST "/v1/ops/onsite/jobs/$(ref_of "$1")/reassign" "$(jq -n --arg a "$2" --arg n "$3" '{agent_id:$a, note:$n}')" ;;
  pause)
    [[ $# -ge 2 ]] || usage
    call POST "/v1/ops/onsite/agents/$(ref_of "$1")/pause" "$(jq -n --arg n "$2" '{note:$n}')" ;;
  unpause)
    call POST "/v1/ops/onsite/agents/$(ref_of "${1:-}")/unpause" '{}' ;;
  agent-link)
    call POST "/v1/ops/onsite/jobs/$(ref_of "${1:-}")/agent-link" '{}' ;;
  *) echo "unknown command: $cmd" >&2; usage ;;
esac
