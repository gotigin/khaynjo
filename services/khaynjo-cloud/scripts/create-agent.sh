#!/usr/bin/env bash
# Create an internal agent (Plane B row) for local/dev or ops.
# Prefer the API when KHAYNJO_OPS_TOKEN is set; else insert via psql.
#
#   ./scripts/create-agent.sh \
#     --agent-id ag_demo \
#     --type sales_and_support \
#     --email demo@khaynjo.com \
#     --name "Demo Agent"
#
# Env:
#   KHAYNJO_CLOUD_API   default http://127.0.0.1:18080
#   KHAYNJO_OPS_TOKEN   required for API path
#   DATABASE_URL        required for psql fallback (never a hosted prod DB by accident)
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
API="${KHAYNJO_CLOUD_API:-http://127.0.0.1:18080}"
AGENT_ID=""
AGENT_TYPE=""
EMAIL=""
NAME=""

usage() {
  sed -n '2,16p' "$0"
  exit 2
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --agent-id) AGENT_ID="${2:-}"; shift 2 ;;
    --type) AGENT_TYPE="${2:-}"; shift 2 ;;
    --email) EMAIL="${2:-}"; shift 2 ;;
    --name) NAME="${2:-}"; shift 2 ;;
    -h|--help) usage ;;
    *) echo "unknown arg: $1" >&2; usage ;;
  esac
done

[[ -n "$AGENT_ID" && -n "$AGENT_TYPE" && -n "$EMAIL" ]] || usage
case "$AGENT_TYPE" in
  sales|support|sales_and_support) ;;
  *) echo "type must be sales, support, or sales_and_support" >&2; exit 2 ;;
esac
NAME="${NAME:-$AGENT_ID}"

if [[ -n "${KHAYNJO_OPS_TOKEN:-}" ]]; then
  curl -fsS -X POST "$API/v1/ops/agents" \
    -H "Content-Type: application/json" \
    -H "X-Ops-Token: $KHAYNJO_OPS_TOKEN" \
    -d "$(jq -n \
      --arg id "$AGENT_ID" \
      --arg email "$EMAIL" \
      --arg name "$NAME" \
      --arg typ "$AGENT_TYPE" \
      '{agent_id:$id,login_email:$email,display_name:$name,agent_type:$typ}')"
  echo
  exit 0
fi

if [[ -z "${DATABASE_URL:-}" ]]; then
  echo "Set KHAYNJO_OPS_TOKEN (API) or DATABASE_URL (psql fallback)." >&2
  exit 2
fi

# Local/dev only: refuse obvious hosted hosts.
case "$DATABASE_URL" in
  *rds.amazonaws.com*|*neon.tech*|*supabase*)
    echo "Refusing DATABASE_URL that looks hosted. Use KHAYNJO_OPS_TOKEN against the API instead." >&2
    exit 2
    ;;
esac

PERSON_ID="$(uuidgen 2>/dev/null || cat /proc/sys/kernel/random/uuid)"
psql "$DATABASE_URL" -v ON_ERROR_STOP=1 -c "
INSERT INTO internal_people (
  person_id, agent_id, login_email, display_name, kind, agent_type, status
) VALUES (
  '$PERSON_ID',
  '$(printf '%s' "$AGENT_ID" | sed "s/'/''/g")',
  lower('$(printf '%s' "$EMAIL" | sed "s/'/''/g")'),
  '$(printf '%s' "$NAME" | sed "s/'/''/g")',
  'agent',
  '$AGENT_TYPE',
  'active'
);
"
echo "created agent_id=$AGENT_ID person_id=$PERSON_ID (via psql)"
