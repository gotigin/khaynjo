#!/usr/bin/env bash
# Switch Khaynjo Cloud billing on AWS from Paddle sandbox to Paddle live.
# Steps and what each one needs: docs/LIVE_BILLING.md. Run from any folder,
# on the owner's machine, signed in to AWS with the default profile (`aws login`).
#
#   ./live-billing-flip.sh check                     read-only: AWS, SES, ECS, the API
#   ./live-billing-flip.sh paddle                    live product + webhook in Paddle, secrets into SSM
#   ./live-billing-flip.sh whatsapp                  Wadhu Connect product key into SSM (WhatsApp on)
#   ./live-billing-flip.sh ecs --cluster C --service S   new task definition revision, then deploy
#   ./live-billing-flip.sh photos --cluster C --service S  private S3 bucket for shop photos, then deploy
#   ./live-billing-flip.sh pins --cluster C --service S    key that seals staff PINs in the cloud, then deploy
#   ./live-billing-flip.sh onsite --cluster C --service S  Paddle product for onsite agent jobs, then deploy
#
# Secrets are typed at a hidden prompt and go straight into SSM SecureString
# parameters; they are never printed, written to a file or put on a command
# line that `ps` could show (the AWS CLI reads them from a temporary file
# descriptor). Every step that changes something says what it will do and
# asks first.
set -euo pipefail

: "${AWS_REGION:=ap-south-1}"
export AWS_REGION
SSM_PREFIX="${SSM_PREFIX:-/khaynjo-cloud/live}"
API_BASE="${API_BASE:-https://api.khaynjo.com}"
SITE_BASE="${SITE_BASE:-https://khaynjo.com}"
PADDLE_API="https://api.paddle.com"
WEBHOOK_URL="$API_BASE/v1/billing/webhooks/paddle"
TAX_CATEGORY="${TAX_CATEGORY:-saas}"

die() { echo "ERROR: $*" >&2; exit 1; }
note() { echo "== $*"; }
need() { command -v "$1" >/dev/null || die "$1 is not installed"; }
confirm() {
  local answer
  read -r -p "$1 Type yes to go on: " answer
  [[ "$answer" == yes ]] || die "stopped, nothing more was changed"
}
secret_prompt() { # name, prefix it must start with -> prints nothing, sets REPLY
  local value
  read -r -s -p "$1 (hidden): " value
  echo
  [[ -n "$value" ]] || die "$1 is empty"
  [[ -z "${2:-}" || "$value" == "$2"* ]] || die "$1 must start with $2 (a sandbox value here would take no money)"
  REPLY="$value"
}
aws_json() { # json, aws args... — runs `aws <args> --cli-input-json file://<private file>`.
  # AWS CLI v2 reads a file:// input more than once, so a <(...) pipe arrives empty the
  # second time ("Invalid JSON received"). A 0600 file in a private dir is read fine and
  # keeps the JSON (secret values included) out of argv; it is removed right after.
  local json="$1" dir status=0; shift
  dir="$(umask 077 && mktemp -d)"
  (umask 077 && printf '%s' "$json" >"$dir/input.json")
  aws "$@" --cli-input-json "file://$dir/input.json" || status=$?
  rm -rf "$dir"
  return "$status"
}
put_secret() { # parameter name, value
  aws_json "$(jq -n --arg n "$1" --arg v "$2" '{Name:$n,Value:$v,Type:"SecureString",Overwrite:true}')" \
    ssm put-parameter >/dev/null || die "could not store $1 in SSM (see above)"
  echo "   stored $1"
}
paddle_said() { # Paddle's error body -> its reason on stderr (never the key)
  echo "   Paddle said:" >&2
  jq -r '.error | "   code: \(.code // "?")\n   detail: \(.detail // "?")"
    + ((.errors // []) | map("\n   field \(.field): \(.message)") | join(""))' <<<"$1" >&2 2>/dev/null \
    || echo "   (no readable error body)" >&2
}
paddle_call() { # curl args... — prints the body on success; on failure prints Paddle's
  # reason on stderr and fails, so a caller's `|| die` stops before anything else runs.
  local out rc=0
  out="$(curl -sS --fail-with-body "$@" -K <(printf 'header = "Authorization: Bearer %s"\n' "$PADDLE_KEY"))" || rc=$?
  if [[ $rc -ne 0 ]]; then
    paddle_said "$out"
    return "$rc"
  fi
  printf '%s' "$out"
}
paddle_post() { # path, json body; API key in $PADDLE_KEY
  paddle_call -X POST "$PADDLE_API$1" -H "Content-Type: application/json" -H "Paddle-Version: 1" \
    --data-binary "$2"
}

paddle_get() { # path; API key in $PADDLE_KEY
  paddle_call "$PADDLE_API$1" -H "Paddle-Version: 1"
}

cmd_check() {
  need aws; need curl; need jq
  note "AWS identity"
  aws sts get-caller-identity --query Account --output text || die "not signed in: aws login"
  note "SES in $AWS_REGION (plan mails from noreply@khaynjo.com)"
  aws sesv2 get-account --query '{production_access:ProductionAccessEnabled,sending:SendingEnabled,max_per_day:SendQuota.Max24HourSend}' --output table || true
  aws sesv2 get-email-identity --email-identity khaynjo.com \
    --query '{verified:VerifiedForSendingStatus,dkim:DkimAttributes.Status}' --output table || echo "   khaynjo.com is not an SES identity"
  note "SSM parameters under $SSM_PREFIX (names only)"
  aws ssm get-parameters-by-path --path "$SSM_PREFIX" --query 'Parameters[].Name' --output text || true
  note "Mail settings of the running service (khaynjo-cloud/khaynjo-cloud; names and plain values only)"
  local td
  td="$(aws ecs describe-services --cluster khaynjo-cloud --services khaynjo-cloud --query 'services[0].taskDefinition' --output text 2>/dev/null || true)"
  if [[ "$td" == arn:* ]]; then
    aws ecs describe-task-definition --task-definition "$td" \
      --query 'taskDefinition.containerDefinitions[0].environment[?starts_with(name, `MAIL_`) || name == `BILLING_MODE`]' --output table || true
  else
    echo "   service khaynjo-cloud not found in cluster khaynjo-cloud"
  fi
  note "The API"
  curl -sS -m 10 "$API_BASE/healthz"; echo
}

cmd_paddle() {
  need aws; need curl; need jq; need openssl
  note "Paddle LIVE: create the Khaynjo product and the webhook destination, store the secrets in SSM"
  echo "   Needs a live API key with product.write, notification_setting.write, transaction.read and"
  echo "   transaction.write, and a live client-side token (docs/LIVE_BILLING.md step 2)."
  secret_prompt "Paddle live API key" "pdl_live_"; PADDLE_KEY="$REPLY"
  secret_prompt "Paddle live client-side token" "live_"; local client_token="$REPLY"

  local product_id="${PADDLE_PRODUCT_ID:-}"
  if [[ -z "$product_id" ]]; then
    confirm "Create the live product 'Kumkaj · Khaynjo' (tax category $TAX_CATEGORY)?"
    product_id="$(paddle_post /products "$(jq -n --arg t "$TAX_CATEGORY" \
      '{name:"Kumkaj · Khaynjo",tax_category:$t,description:"Khaynjo Cloud: live cloud backup and sync for one shop, one year prepaid"}')" \
      | jq -r '.data.id')" || die "Paddle refused the product (see above)"
  fi
  [[ "$product_id" == pro_* ]] || die "no product id came back"
  echo "   product: $product_id"

  # Rerun-safe: a destination for $WEBHOOK_URL that already exists is reused, never deleted or
  # recreated (recreating one would rotate its secret).
  local existing secret
  existing="$(paddle_get "/notification-settings" \
    | jq -c --arg d "$WEBHOOK_URL" '[.data[] | select(.destination == $d)]')" \
    || die "could not list Paddle's webhook destinations (see above)"
  case "$(jq 'length' <<<"$existing")" in
    0)
      confirm "Create the live webhook destination $WEBHOOK_URL (transaction.completed only)?"
      secret="$(paddle_post /notification-settings "$(jq -n --arg d "$WEBHOOK_URL" \
        '{description:"Khaynjo Cloud API (live)",type:"url",destination:$d,subscribed_events:["transaction.completed"],api_version:1}')" \
        | jq -r '.data.endpoint_secret_key')" || die "Paddle refused the webhook destination (see above)"
      echo "   webhook destination created"
      ;;
    1)
      secret="$(jq -r '.[0].endpoint_secret_key' <<<"$existing")"
      echo "   webhook destination already exists ($(jq -r '.[0].id' <<<"$existing")), reusing it"
      jq -e '.[0].active == true' <<<"$existing" >/dev/null \
        || echo "   NOTE: it is not active; turn it on in Paddle > Developer tools > Notifications"
      jq -e '[.[0].subscribed_events[]? | (.name? // .)] | index("transaction.completed")' <<<"$existing" >/dev/null \
        || echo "   NOTE: it is not subscribed to transaction.completed; add that event in Paddle"
      ;;
    *)
      die "Paddle has more than one destination for $WEBHOOK_URL; leave one active and tell support which, nothing was changed"
      ;;
  esac
  [[ "$secret" == pdl_ntfset_* ]] || die "no webhook secret came back"

  confirm "Store the API key, client token, webhook secret and product id in SSM under $SSM_PREFIX?"
  put_secret "$SSM_PREFIX/PADDLE_API_KEY" "$PADDLE_KEY"
  put_secret "$SSM_PREFIX/PADDLE_CLIENT_TOKEN" "$client_token"
  put_secret "$SSM_PREFIX/PADDLE_WEBHOOK_SECRET" "$secret"
  put_secret "$SSM_PREFIX/PADDLE_PRODUCT_ID" "$product_id"
  if ! aws ssm get-parameter --name "$SSM_PREFIX/KHAYNJO_OPS_TOKEN" --query Parameter.Name --output text >/dev/null 2>&1; then
    # Support's token for moving or removing a paid year (docs/LIVE_BILLING.md).
    put_secret "$SSM_PREFIX/KHAYNJO_OPS_TOKEN" "$(openssl rand -hex 32)"
  fi
  unset PADDLE_KEY client_token secret
  note "Done. Next: ./live-billing-flip.sh ecs --cluster <cluster> --service <service>"
}

# WhatsApp through Wadhu Connect: Khaynjo's product key for Connect. The same
# value goes into Connect's .env as CONNECT_PRODUCT_KEYS=khaynjo=<key>
# (wadhu: apps/wadhu-connect/docs/INTEGRATOR.md § Client API).
cmd_whatsapp() {
  need aws; need jq
  aws sts get-caller-identity --query Account --output text >/dev/null || die "not signed in: aws login"
  note "Khaynjo's key for Wadhu Connect (at least 32 characters; e.g. openssl rand -hex 32)"
  secret_prompt "WADHU_CONNECT_KEY"
  [[ ${#REPLY} -ge 32 ]] || die "the key is shorter than 32 characters"
  confirm "Store it as $SSM_PREFIX/WADHU_CONNECT_KEY?"
  put_secret "$SSM_PREFIX/WADHU_CONNECT_KEY" "$REPLY"
  unset REPLY
  note "Done. Put the same key in Connect's .env (CONNECT_PRODUCT_KEYS=khaynjo=<key>) and deploy Connect; then ./live-billing-flip.sh ecs …"
}

# The task definition's container with billing switched to live: the
# environment entries set below replace any of the same name, and the four
# Paddle values and the ops token come from the SSM parameters `paddle`
# stored; with `1` as the second argument, also WADHU_CONNECT_KEY (`whatsapp`).
patch_task_definition() { # task definition JSON on stdin, account id, whatsapp 1|0
  jq --arg prefix "$SSM_PREFIX" --arg region "$AWS_REGION" --arg account "$1" \
     --arg site "$SITE_BASE" --arg api "$API_BASE" --arg wa "${2:-0}" '
    def setenv($pairs): (.environment // []) as $e
      | .environment = ([$e[] | select(.name as $n | ($pairs | map(.name) | index($n)) | not)] + $pairs);
    def setsecrets($pairs): (.secrets // []) as $s
      | .secrets = ([$s[] | select(.name as $n | ($pairs | map(.name) | index($n)) | not)] + $pairs);
    .taskDefinition
    | {family, taskRoleArn, executionRoleArn, networkMode, containerDefinitions, volumes,
       placementConstraints, requiresCompatibilities, cpu, memory, runtimePlatform,
       ephemeralStorage, pidMode, ipcMode, proxyConfiguration, inferenceAccelerators}
    | with_entries(select(.value != null))
    | .containerDefinitions[0] |= (
        setenv([
          {name:"BILLING_ENABLED", value:"1"},
          {name:"BILLING_MODE", value:"live"},
          {name:"BILLING_DEFAULT_PROVIDER", value:"paddle"},
          {name:"BILLING_ALLOW_MOCK", value:"0"},
          {name:"BILLING_SUCCESS_URL", value:($site + "/account?billing=success")},
          {name:"BILLING_CANCEL_URL", value:($site + "/account?billing=cancel")},
          {name:"PUBLIC_API_BASE", value:$api}
        ] )
        | .environment |= map(select(.name | IN("PADDLE_API_KEY","PADDLE_CLIENT_TOKEN","PADDLE_WEBHOOK_SECRET","PADDLE_PRODUCT_ID","KHAYNJO_OPS_TOKEN","WADHU_CONNECT_KEY","MAIL_SMTP_URL","DEV_AUTH_BYPASS") | not))
        | setsecrets(["PADDLE_API_KEY","PADDLE_CLIENT_TOKEN","PADDLE_WEBHOOK_SECRET","PADDLE_PRODUCT_ID","KHAYNJO_OPS_TOKEN"]
            + (if $wa == "1" then ["WADHU_CONNECT_KEY"] else [] end)
            | map({name: ., valueFrom: ("arn:aws:ssm:" + $region + ":" + $account + ":parameter" + $prefix + "/" + .)}))
      )'
}

cmd_ecs() {
  need aws; need jq
  local cluster="" service=""
  while [[ $# -gt 0 ]]; do
    case "$1" in
      --cluster) cluster="$2"; shift 2 ;;
      --service) service="$2"; shift 2 ;;
      *) die "unknown argument $1" ;;
    esac
  done
  [[ -n "$cluster" && -n "$service" ]] || die "usage: ecs --cluster <cluster> --service <service> (aws ecs list-services --cluster <cluster>)"
  local account current td patched health
  health="$(curl -sS -m 10 "$API_BASE/healthz" || true)"
  [[ "$(jq -r '.billing_year // empty' <<<"$health" 2>/dev/null)" == prepaid ]] \
    || die "$API_BASE runs a build older than the prepaid-year one (healthz: $health). Deploy the current main in sandbox first (docs/LIVE_BILLING.md step 1)."
  account="$(aws sts get-caller-identity --query Account --output text)"
  current="$(aws ecs describe-services --cluster "$cluster" --services "$service" --query 'services[0].taskDefinition' --output text)"
  [[ "$current" == arn:* ]] || die "service $service not found in $cluster"
  note "Current task definition: $current"
  td="$(aws ecs describe-task-definition --task-definition "$current")"
  local wa=0
  if aws ssm get-parameter --name "$SSM_PREFIX/WADHU_CONNECT_KEY" --query Parameter.Name --output text >/dev/null 2>&1; then
    wa=1
    note "WhatsApp: $SSM_PREFIX/WADHU_CONNECT_KEY found, the API will use Wadhu Connect"
  else
    note "WhatsApp stays off: no $SSM_PREFIX/WADHU_CONNECT_KEY (./live-billing-flip.sh whatsapp)"
  fi
  patched="$(printf '%s' "$td" | patch_task_definition "$account" "$wa")"
  note "Changes to the container (environment and secrets; secret values are not shown)"
  diff <(printf '%s' "$td" | jq -S '.taskDefinition.containerDefinitions[0] | {environment: (.environment // [] | sort_by(.name)), secrets: (.secrets // [] | sort_by(.name))}') \
       <(printf '%s' "$patched" | jq -S '.containerDefinitions[0] | {environment: (.environment // [] | sort_by(.name)), secrets: (.secrets // [] | sort_by(.name))}') || true
  confirm "Register this as a new revision and deploy it to $service (real money from then on)?"
  local new
  new="$(aws_json "$patched" ecs register-task-definition --query 'taskDefinition.taskDefinitionArn' --output text)" \
    || die "AWS refused the new task definition (see above); nothing was deployed"
  [[ "$new" == arn:aws:ecs:* ]] || die "no task definition ARN came back; nothing was deployed"
  aws ecs update-service --cluster "$cluster" --service "$service" --task-definition "$new" >/dev/null
  note "Deploying $new. Waiting until the service is stable (a few minutes)…"
  aws ecs wait services-stable --cluster "$cluster" --services "$service"
  note "Back to the old revision if anything is wrong:"
  echo "   aws ecs update-service --cluster $cluster --service $service --task-definition $current"
  curl -sS -m 10 "$API_BASE/healthz"; echo
}

# Photo sync (owner plan step 8): a private bucket, the task role allowed to
# read, write and delete under shops/ only, and PHOTO_BUCKET on the container.
cmd_photos() {
  need aws; need jq
  local cluster="" service=""
  while [[ $# -gt 0 ]]; do
    case "$1" in
      --cluster) cluster="$2"; shift 2 ;;
      --service) service="$2"; shift 2 ;;
      *) die "unknown argument $1" ;;
    esac
  done
  [[ -n "$cluster" && -n "$service" ]] || die "usage: photos --cluster <cluster> --service <service>"
  local account bucket current td role patched new
  account="$(aws sts get-caller-identity --query Account --output text)" || die "not signed in: aws login"
  bucket="${PHOTO_BUCKET:-khaynjo-cloud-photos-$account}"
  current="$(aws ecs describe-services --cluster "$cluster" --services "$service" --query 'services[0].taskDefinition' --output text)"
  [[ "$current" == arn:* ]] || die "service $service not found in $cluster"
  td="$(aws ecs describe-task-definition --task-definition "$current")"
  role="$(jq -r '.taskDefinition.taskRoleArn // empty' <<<"$td")"
  [[ -n "$role" ]] || die "the task definition has no task role: give it one (it also sends the SES mail) and run this again"
  note "Bucket $bucket in $AWS_REGION (private, encrypted); role ${role##*/} may get/put/delete shops/*; PHOTO_BUCKET=$bucket on $service"
  confirm "Create or reuse the bucket, set the role's policy, then register and deploy a new revision?"
  if ! aws s3api head-bucket --bucket "$bucket" 2>/dev/null; then
    aws s3api create-bucket --bucket "$bucket" --create-bucket-configuration "LocationConstraint=$AWS_REGION" >/dev/null \
      || die "could not create the bucket (see above)"
  fi
  aws s3api put-public-access-block --bucket "$bucket" --public-access-block-configuration \
    BlockPublicAcls=true,IgnorePublicAcls=true,BlockPublicPolicy=true,RestrictPublicBuckets=true
  aws_json "$(jq -n --arg b "$bucket" '{Bucket:$b, ServerSideEncryptionConfiguration:{Rules:[{ApplyServerSideEncryptionByDefault:{SSEAlgorithm:"AES256"}}]}}')" \
    s3api put-bucket-encryption || die "could not set the bucket's encryption"
  aws_json "$(jq -n --arg r "${role##*/}" --arg b "$bucket" '{RoleName:$r, PolicyName:"khaynjo-cloud-photos",
      PolicyDocument: ({Version:"2012-10-17", Statement:[{Effect:"Allow",
        Action:["s3:GetObject","s3:PutObject","s3:DeleteObject"],
        Resource:("arn:aws:s3:::" + $b + "/shops/*")}]} | tojson)}')" \
    iam put-role-policy || die "could not give the task role the photo policy"
  patched="$(jq --arg b "$bucket" '
    .taskDefinition
    | {family, taskRoleArn, executionRoleArn, networkMode, containerDefinitions, volumes,
       placementConstraints, requiresCompatibilities, cpu, memory, runtimePlatform,
       ephemeralStorage, pidMode, ipcMode, proxyConfiguration, inferenceAccelerators}
    | with_entries(select(.value != null))
    | .containerDefinitions[0].environment = ([(.containerDefinitions[0].environment // [])[]
        | select(.name != "PHOTO_BUCKET" and .name != "PHOTO_DIR")] + [{name:"PHOTO_BUCKET", value:$b}])' <<<"$td")"
  new="$(aws_json "$patched" ecs register-task-definition --query 'taskDefinition.taskDefinitionArn' --output text)" \
    || die "AWS refused the new task definition (see above); nothing was deployed"
  [[ "$new" == arn:aws:ecs:* ]] || die "no task definition ARN came back; nothing was deployed"
  aws ecs update-service --cluster "$cluster" --service "$service" --task-definition "$new" >/dev/null
  note "Deploying $new. Waiting until the service is stable (a few minutes)…"
  aws ecs wait services-stable --cluster "$cluster" --services "$service"
  note "Back to the old revision if anything is wrong:"
  echo "   aws ecs update-service --cluster $cluster --service $service --task-definition $current"
}

# Staff PIN backup (user decision 2026-12-24): the API keeps each staff
# member's PIN hash sealed with PIN_SEAL_KEY (src/pin_seal.rs). The key is
# made once and NEVER replaced: a new key leaves every PIN sealed so far
# unreadable (those shops' teams would set PINs again after a restore).
cmd_pins() {
  need aws; need jq
  local cluster="" service=""
  while [[ $# -gt 0 ]]; do
    case "$1" in
      --cluster) cluster="$2"; shift 2 ;;
      --service) service="$2"; shift 2 ;;
      *) die "unknown argument $1" ;;
    esac
  done
  [[ -n "$cluster" && -n "$service" ]] || die "usage: pins --cluster <cluster> --service <service>"
  local account current td patched new
  account="$(aws sts get-caller-identity --query Account --output text)" || die "not signed in: aws login"
  current="$(aws ecs describe-services --cluster "$cluster" --services "$service" --query 'services[0].taskDefinition' --output text)"
  [[ "$current" == arn:* ]] || die "service $service not found in $cluster"
  td="$(aws ecs describe-task-definition --task-definition "$current")"
  if aws ssm get-parameter --name "$SSM_PREFIX/PIN_SEAL_KEY" --query Parameter.Name --output text >/dev/null 2>&1; then
    note "$SSM_PREFIX/PIN_SEAL_KEY exists: kept as it is"
  else
    confirm "Make a new random key as $SSM_PREFIX/PIN_SEAL_KEY (made once, never replaced)?"
    put_secret "$SSM_PREFIX/PIN_SEAL_KEY" "$(openssl rand -hex 32)"
  fi
  patched="$(jq --arg ref "arn:aws:ssm:$AWS_REGION:$account:parameter$SSM_PREFIX/PIN_SEAL_KEY" '
    .taskDefinition
    | {family, taskRoleArn, executionRoleArn, networkMode, containerDefinitions, volumes,
       placementConstraints, requiresCompatibilities, cpu, memory, runtimePlatform,
       ephemeralStorage, pidMode, ipcMode, proxyConfiguration, inferenceAccelerators}
    | with_entries(select(.value != null))
    | .containerDefinitions[0].environment = [(.containerDefinitions[0].environment // [])[] | select(.name != "PIN_SEAL_KEY")]
    | .containerDefinitions[0].secrets = ([(.containerDefinitions[0].secrets // [])[] | select(.name != "PIN_SEAL_KEY")]
        + [{name:"PIN_SEAL_KEY", valueFrom:$ref}])' <<<"$td")"
  confirm "Register a new revision with PIN_SEAL_KEY from SSM and deploy it to $service?"
  new="$(aws_json "$patched" ecs register-task-definition --query 'taskDefinition.taskDefinitionArn' --output text)" \
    || die "AWS refused the new task definition (see above); nothing was deployed"
  [[ "$new" == arn:aws:ecs:* ]] || die "no task definition ARN came back; nothing was deployed"
  aws ecs update-service --cluster "$cluster" --service "$service" --task-definition "$new" >/dev/null
  note "Deploying $new. Waiting until the service is stable (a few minutes)…"
  aws ecs wait services-stable --cluster "$cluster" --services "$service"
  note "Back to the old revision if anything is wrong:"
  echo "   aws ecs update-service --cluster $cluster --service $service --task-definition $current"
}

# Onsite agent jobs (docs/CLOUD_PLANS.md §2.6): Gotigin sells each job under
# its own Paddle product (ad-hoc price per job), so it shows apart from the
# cloud year on receipts and reports. PADDLE_ONSITE_PRODUCT_ID is not a
# secret, so it goes on the container as a plain value.
cmd_onsite() {
  need aws; need curl; need jq
  local cluster="" service=""
  while [[ $# -gt 0 ]]; do
    case "$1" in
      --cluster) cluster="$2"; shift 2 ;;
      --service) service="$2"; shift 2 ;;
      *) die "unknown argument $1" ;;
    esac
  done
  [[ -n "$cluster" && -n "$service" ]] || die "usage: onsite --cluster <cluster> --service <service>"
  local current td patched new product_id="${PADDLE_ONSITE_PRODUCT_ID:-}"
  local category="${ONSITE_TAX_CATEGORY:-implementation-services}"
  current="$(aws ecs describe-services --cluster "$cluster" --services "$service" --query 'services[0].taskDefinition' --output text)"
  [[ "$current" == arn:* ]] || die "service $service not found in $cluster"
  td="$(aws ecs describe-task-definition --task-definition "$current")"
  if [[ -z "$product_id" ]]; then
    product_id="$(jq -r '[.taskDefinition.containerDefinitions[0].environment // [] | .[] | select(.name == "PADDLE_ONSITE_PRODUCT_ID") | .value][0] // empty' <<<"$td")"
    [[ -n "$product_id" ]] && note "The service already has PADDLE_ONSITE_PRODUCT_ID=$product_id; nothing to do" && return 0
    note "Paddle LIVE: create the product onsite jobs are sold under (tax category $category)"
    echo "   Needs the live API key (product.write). If Paddle refuses the tax category, ask Paddle to"
    echo "   enable it, or run again with ONSITE_TAX_CATEGORY=standard."
    secret_prompt "Paddle live API key" "pdl_live_"; PADDLE_KEY="$REPLY"
    confirm "Create the live product 'Kumkaj · Khaynjo onsite help' (tax category $category)?"
    product_id="$(paddle_post /products "$(jq -n --arg t "$category" \
      '{name:"Kumkaj · Khaynjo onsite help",tax_category:$t,description:"Setup, templates and onsite help for the Khaynjo shop software, done by a Gotigin agent"}')" \
      | jq -r '.data.id')" || die "Paddle refused the product (see above)"
    unset PADDLE_KEY
  fi
  [[ "$product_id" == pro_* ]] || die "no product id (pro_...)"
  echo "   product: $product_id"
  patched="$(jq --arg p "$product_id" '
    .taskDefinition
    | {family, taskRoleArn, executionRoleArn, networkMode, containerDefinitions, volumes,
       placementConstraints, requiresCompatibilities, cpu, memory, runtimePlatform,
       ephemeralStorage, pidMode, ipcMode, proxyConfiguration, inferenceAccelerators}
    | with_entries(select(.value != null))
    | .containerDefinitions[0].environment = ([(.containerDefinitions[0].environment // [])[]
        | select(.name != "PADDLE_ONSITE_PRODUCT_ID")] + [{name:"PADDLE_ONSITE_PRODUCT_ID", value:$p}])' <<<"$td")"
  confirm "Register a new revision with PADDLE_ONSITE_PRODUCT_ID=$product_id and deploy it to $service?"
  new="$(aws_json "$patched" ecs register-task-definition --query 'taskDefinition.taskDefinitionArn' --output text)" \
    || die "AWS refused the new task definition (see above); nothing was deployed"
  [[ "$new" == arn:aws:ecs:* ]] || die "no task definition ARN came back; nothing was deployed"
  aws ecs update-service --cluster "$cluster" --service "$service" --task-definition "$new" >/dev/null
  note "Deploying $new. Waiting until the service is stable (a few minutes)…"
  aws ecs wait services-stable --cluster "$cluster" --services "$service"
  note "Back to the old revision if anything is wrong:"
  echo "   aws ecs update-service --cluster $cluster --service $service --task-definition $current"
}

case "${1:-}" in
  check) shift; cmd_check "$@" ;;
  paddle) shift; cmd_paddle "$@" ;;
  whatsapp) shift; cmd_whatsapp "$@" ;;
  ecs) shift; cmd_ecs "$@" ;;
  photos) shift; cmd_photos "$@" ;;
  pins) shift; cmd_pins "$@" ;;
  onsite) shift; cmd_onsite "$@" ;;
  __patch) shift; patch_task_definition "$@" ;; # for scripts/test-live-billing-flip.sh only
  *) sed -n '2,14p' "$0"; exit 2 ;;
esac
