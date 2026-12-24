#!/usr/bin/env bash
# Read-only check of Khaynjo Cloud's safety net on AWS, before a release.
#
#   ./services/khaynjo-cloud/scripts/check-cloud-safety.sh [--region ap-south-1]
#
# It only reads (describe/list calls). It changes nothing, so it is safe to run
# at any time. For each RDS PostgreSQL instance in the region it checks:
#   - automated backups kept for at least 7 days, and the latest restorable time
#     is recent (point-in-time restore works)
#   - deletion protection is on
#   - storage is encrypted
# and for the account:
#   - at least one CloudWatch alarm watches the cloud API (load balancer target
#     health or 5xx) or the database, and it notifies someone (an SNS action)
#   - the ECS service is running the tasks it wants
#
# Each line says OK, WARN or FAIL. The exit code is 1 when anything FAILs.
# Owner decision on what to change comes after reading the result; this script
# never fixes anything itself.
set -uo pipefail

REGION="ap-south-1"
CLUSTER="khaynjo-cloud"
SERVICE="khaynjo-cloud"
MIN_DAYS=7
while [[ $# -gt 0 ]]; do
  case "$1" in
    --region) REGION="$2"; shift 2 ;;
    --cluster) CLUSTER="$2"; shift 2 ;;
    --service) SERVICE="$2"; shift 2 ;;
    -h|--help) sed -n '2,20p' "$0"; exit 0 ;;
    *) echo "unknown option: $1" >&2; exit 2 ;;
  esac
done

command -v aws >/dev/null || { echo "FAIL aws CLI not found" >&2; exit 2; }
command -v jq >/dev/null || { echo "FAIL jq not found" >&2; exit 2; }

fails=0
ok()   { echo "OK   $*"; }
warn() { echo "WARN $*"; }
fail() { echo "FAIL $*"; fails=$((fails + 1)); }

if ! aws sts get-caller-identity --region "$REGION" >/dev/null 2>&1; then
  echo "FAIL not signed in to AWS (run: aws login)"; exit 1
fi

echo "== RDS ($REGION)"
dbs=$(aws rds describe-db-instances --region "$REGION" --output json 2>&1) || { fail "describe-db-instances: $dbs"; dbs='{"DBInstances":[]}'; }
count=$(jq '[.DBInstances[] | select(.Engine | test("postgres"))] | length' <<<"$dbs")
[[ "$count" -gt 0 ]] || fail "no PostgreSQL instance found in $REGION"
now=$(date -u +%s)
while IFS= read -r db; do
  [[ -z "$db" ]] && continue
  id=$(jq -r .DBInstanceIdentifier <<<"$db")
  days=$(jq -r .BackupRetentionPeriod <<<"$db")
  if [[ "$days" -ge "$MIN_DAYS" ]]; then ok "$id: automated backups kept $days days"
  elif [[ "$days" -gt 0 ]]; then fail "$id: automated backups kept only $days day(s) (want $MIN_DAYS+)"
  else fail "$id: automated backups are OFF"; fi
  latest=$(jq -r '.LatestRestorableTime // empty' <<<"$db")
  if [[ -n "$latest" ]]; then
    age=$(( (now - $(date -u -d "$latest" +%s)) / 60 ))
    if [[ "$age" -le 60 ]]; then ok "$id: can restore to $latest ($age min ago)"
    else warn "$id: latest restorable time is $age min old ($latest)"; fi
  else
    fail "$id: no latest restorable time (point-in-time restore not available)"
  fi
  [[ "$(jq -r .DeletionProtection <<<"$db")" == "true" ]] && ok "$id: deletion protection on" || fail "$id: deletion protection OFF"
  [[ "$(jq -r .StorageEncrypted <<<"$db")" == "true" ]] && ok "$id: storage encrypted" || warn "$id: storage NOT encrypted (can only be changed by restoring into a new encrypted instance)"
  [[ "$(jq -r .MultiAZ <<<"$db")" == "true" ]] && ok "$id: Multi-AZ" || warn "$id: single-AZ (an AZ outage stops the cloud until AWS recovers it; costs about double to change)"
  [[ "$(jq -r .PubliclyAccessible <<<"$db")" == "false" ]] && ok "$id: not publicly accessible" || fail "$id: PUBLICLY ACCESSIBLE"
  snaps=$(aws rds describe-db-snapshots --region "$REGION" --db-instance-identifier "$id" --snapshot-type manual --query 'length(DBSnapshots)' --output text 2>/dev/null || echo "?")
  echo "     $id: manual snapshots: $snaps (kept until deleted; automated ones go after $days days)"
done < <(jq -c '.DBInstances[] | select(.Engine | test("postgres"))' <<<"$dbs")

echo "== CloudWatch alarms ($REGION)"
alarms=$(aws cloudwatch describe-alarms --region "$REGION" --output json 2>&1) || { fail "describe-alarms: $alarms"; alarms='{"MetricAlarms":[]}'; }
watch=$(jq '[.MetricAlarms[] | select((.Namespace // "") | test("ApplicationELB|RDS|ECS"))]' <<<"$alarms")
n=$(jq length <<<"$watch")
if [[ "$n" -eq 0 ]]; then
  fail "no alarm watches the load balancer, the database or ECS (nobody is told if the cloud goes down)"
else
  jq -r '.[] | "     \(.AlarmName): \(.Namespace) \(.MetricName) state=\(.StateValue) actions=\(.AlarmActions | length)"' <<<"$watch"
  notify=$(jq '[.[] | select((.AlarmActions | length) > 0)] | length' <<<"$watch")
  [[ "$notify" -gt 0 ]] && ok "$notify alarm(s) notify someone" || fail "alarms exist but none has an action (no one is told)"
fi
topics=$(aws sns list-topics --region "$REGION" --query 'length(Topics)' --output text 2>/dev/null || echo "?")
echo "     SNS topics in $REGION: $topics"

echo "== ECS $CLUSTER/$SERVICE"
svc=$(aws ecs describe-services --region "$REGION" --cluster "$CLUSTER" --services "$SERVICE" --output json 2>&1) || { fail "describe-services: $svc"; svc='{"services":[]}'; }
if [[ "$(jq '.services | length' <<<"$svc")" -eq 1 ]]; then
  want=$(jq '.services[0].desiredCount' <<<"$svc"); run=$(jq '.services[0].runningCount' <<<"$svc")
  td=$(jq -r '.services[0].taskDefinition | split("/") | last' <<<"$svc")
  [[ "$run" -ge "$want" && "$want" -gt 0 ]] && ok "running $run of $want task(s), task definition $td" || fail "running $run of $want task(s), task definition $td"
else
  fail "service $SERVICE not found in cluster $CLUSTER"
fi

echo "== Live API"
if command -v curl >/dev/null; then
  hz=$(curl -fsS --max-time 10 https://api.khaynjo.com/healthz 2>&1) && ok "healthz: $hz" || fail "healthz did not answer: $hz"
fi

echo
if [[ "$fails" -gt 0 ]]; then echo "$fails FAIL line(s). Nothing was changed."; exit 1; fi
echo "No FAIL lines. Nothing was changed."
