#!/usr/bin/env bash
# Runs live-billing-flip.sh `paddle` and `ecs` against stand-in `aws` and `curl`
# commands (nothing real is called). The stand-in `aws` reads every
# --cli-input-json file:// input twice, as AWS CLI v2 does, so a <(...) pipe fails here
# the way it failed on the owner's machine.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
work="$(mktemp -d)"; trap 'rm -rf "$work"' EXIT
mkdir "$work/bin"; calls="$work/calls"; export CALLS="$calls"

cat >"$work/bin/aws" <<'STUB'
#!/usr/bin/env bash
echo "aws $*" >>"$CALLS"
for a in "$@"; do case "$a" in file://*)
  f="${a#file://}"
  jq -e . "$f" >/dev/null 2>&1 || { echo "Invalid JSON received (1st read)" >&2; exit 252; }
  jq -e . "$f" >/dev/null 2>&1 || { echo "Invalid JSON received (2nd read)" >&2; exit 252; }
  [[ "$(stat -c %a "$f")" == 600 ]] || { echo "input file is not 0600" >&2; exit 1; }
  echo "input $(jq -c 'if .Value then {Name, len: (.Value|length)} else {family, secrets: [.containerDefinitions[0].secrets[].name]} end' "$f")" >>"$CALLS"
esac; done
case "$*" in
  "sts get-caller-identity"*) echo 123456789012 ;;
  "ecs describe-services"*) echo "arn:aws:ecs:ap-south-1:123456789012:task-definition/khaynjo-cloud:9" ;;
  "ecs describe-task-definition"*) echo '{"taskDefinition":{"family":"khaynjo-cloud","revision":9,"status":"ACTIVE","containerDefinitions":[{"name":"api","environment":[{"name":"BILLING_MODE","value":"sandbox"}],"secrets":[]}]}}' ;;
  "ecs register-task-definition"*) echo "arn:aws:ecs:ap-south-1:123456789012:task-definition/khaynjo-cloud:10" ;;
  "ssm get-parameter "*) exit 254 ;;
esac
STUB
cat >"$work/bin/curl" <<'STUB'
#!/usr/bin/env bash
echo "curl $*" >>"$CALLS"
case "$*" in
  *healthz*) echo '{"ok":true,"billing_year":"prepaid"}' ;;
  *"-X POST"*notification-settings*) echo '{"data":{"endpoint_secret_key":"pdl_ntfset_01new"}}' ;;
  *notification-settings*) echo '{"data":[{"id":"ntfset_01","destination":"https://api.khaynjo.com/v1/billing/webhooks/paddle","active":true,"subscribed_events":[{"name":"transaction.completed"}],"endpoint_secret_key":"pdl_ntfset_01live"}]}' ;;
esac
STUB
chmod +x "$work/bin/"*
export PATH="$work/bin:$PATH"

fail() { echo "FAIL: $*" >&2; cat "$calls" >&2; exit 1; }

: >"$calls"
printf 'pdl_live_apikey_x\nlive_tok\nyes\n' | PADDLE_PRODUCT_ID=pro_01test "$here/live-billing-flip.sh" paddle >/dev/null \
  || fail "paddle step"
grep -q -- '-X POST' "$calls" && fail "paddle step created a second webhook destination"
[[ "$(grep -c '^input {"Name"' "$calls")" == 5 ]] || fail "paddle step did not store all five parameters"
grep -q 'pdl_live_apikey_x\|live_tok' "$calls" && fail "a secret reached a command line"

: >"$calls"
printf 'yes\n' | "$here/live-billing-flip.sh" ecs --cluster c --service s >/dev/null || fail "ecs step"
grep -q '^aws ecs update-service --cluster c --service s --task-definition arn:aws:ecs:ap-south-1:123456789012:task-definition/khaynjo-cloud:10' "$calls" \
  || fail "ecs step did not deploy the new revision"
grep -q '^input {"family":"khaynjo-cloud","secrets":\["PADDLE_API_KEY"' "$calls" || fail "ecs step sent the wrong task definition"

leftover="$(find "${TMPDIR:-/tmp}" -maxdepth 2 -name input.json -newer "$calls" 2>/dev/null || true)"
[[ -z "$leftover" ]] || fail "temp input files were left behind: $leftover"
echo "live-billing-flip: paddle and ecs steps OK"
