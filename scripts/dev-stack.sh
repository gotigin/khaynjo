#!/usr/bin/env bash
# Local dev stack for one Kumkaj site. Owner rule: dev = complete local, deploy = complete
# production — nothing started here talks to production Firebase, AWS, mail or live billing.
#
#   scripts/dev-stack.sh <site> up        start (reuses what this script already runs)
#   scripts/dev-stack.sh <site> down      stop what this script started
#   scripts/dev-stack.sh <site> status
#   scripts/dev-stack.sh <site> stop-recorded <file>
#                                         stop only what an `up` run with DEV_STACK_RECORD=<file>
#                                         started (the preview scripts use this)
#   <site>: kumkaj | khaynjo | moklanjo | kirano | tabiyat
#
# What runs, all on this machine:
#   every site     Firebase Auth Emulator for the site's own project. Accounts made in it are kept
#                  between runs in sites/<site>/.dev/ (git-ignored). The Firebase CLI runs with its
#                  own empty config in .dev/ (not your login, not your usage-reporting setting),
#                  CI=1 (no message-of-the-day download), no update check and no Google
#                  metadata-server probe, so it makes no outside connection at all.
#   product sites  + the product's own dev database and Mailpit: services/<product>-cloud/
#                    docker-compose.yml (containers <product>-cloud-db / -mailpit), the same data
#                    ./khaynjo-dev uses. The API brings the database to its migrations at start;
#                    when that would change it, the database is dumped first to
#                    sites/<site>/.dev/db-backups/.
#                  + the product's cloud API, debug build: accepts the emulator's sign-ins,
#                    billing in Paddle sandbox only, mail to Mailpit only, no AWS credentials.
#                  Only containers this script started are stopped again.
#   Listening: the emulator and the API listen on 127.0.0.1 only, except for khaynjo, whose site
#   is served to the LAN (phones, other tills) — there they listen on 0.0.0.0. DEV_LAN=1 / 0
#   overrides that for any site.
#
# Pages pick local or production by their own address (sites/_shared/client/dev-mode.js); the
# ports below must match sites/<site>/client/site-env.js. sites/<site>/scripts/preview-web.sh
# (and khaynjo's run-web.sh) start this stack before serving and stop what they started when
# they stop. Only what this script started is ever stopped: a port another program holds is
# refused, never freed, and a PID is signalled only while it is still the process started here.
#
# Env: DEV_HOST      address phones/browsers use for return links (default: this machine's LAN IP
#                    when listening on the LAN, else 127.0.0.1)
#      DEV_LAN       1 = listen on 0.0.0.0, 0 = 127.0.0.1 (default: 1 for khaynjo, 0 otherwise)
#      FIREBASE_BIN  firebase CLI (default: `firebase` on PATH; install: npm i -g firebase-tools)
#      DEV_BILLING   mock (default: unpaid, fully local) | paddle (opt-in Paddle sandbox —
#                    WARNING: sandbox shares the seller account with deployed APIs, so Paddle
#                    may also write those purchases into production RDS)
#      DEV_STACK_RECORD=<file>  `up` appends what it started (for stop-recorded)
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
SITE="${1:-}"
CMD="${2:-up}"

die() { echo "dev-stack ($SITE): $*" >&2; exit 1; }
note() { echo "dev-stack ($SITE): $*" 2>/dev/null || true; }

PRODUCT=""
case "$SITE" in
  kumkaj)   PROJECT=kumkaj-b32abc;  AUTH_PORT=9110; SITE_PORT=8010 ;;
  # SMTP/MAIL_UI ports: as published in services/<product>-cloud/docker-compose.yml.
  moklanjo) PROJECT=moklanjo-com;   AUTH_PORT=9111; SITE_PORT=8011; PRODUCT=moklanjo; API_PORT=18081; DB_PORT=5434; SMTP_PORT=1026; MAIL_UI_PORT=8026 ;;
  khaynjo)  PROJECT=khaynjo-2b2a2;  AUTH_PORT=9112; SITE_PORT=8012; PRODUCT=khaynjo;  API_PORT=18080; DB_PORT=5433; SMTP_PORT=1025; MAIL_UI_PORT=8025 ;;
  kirano)   PROJECT=kirano-shop;    AUTH_PORT=9113; SITE_PORT=8013; PRODUCT=kirano;   API_PORT=18082; DB_PORT=5435; SMTP_PORT=1027; MAIL_UI_PORT=8027 ;;
  tabiyat)  PROJECT=tabiyat-shop;   AUTH_PORT=9114; SITE_PORT=8014; PRODUCT=tabiyat;  API_PORT=18083; DB_PORT=5436; SMTP_PORT=1028; MAIL_UI_PORT=8028 ;;
  *) sed -n '5,11p' "$0" >&2; exit 2 ;;
esac
HUB_PORT=$((AUTH_PORT - 4700))   # 9110 → 4410 …: each emulator needs its own hub/logging ports
LOG_PORT=$((AUTH_PORT - 4600))
DEV="$ROOT/sites/$SITE/.dev"
SVC="$ROOT/services/${PRODUCT:-none}-cloud"
EMU_PID="$DEV/emulator.pid"
API_PID="$DEV/api.pid"
API_BIN="$SVC/target/debug/$PRODUCT-cloud"

LAN="${DEV_LAN:-}"
[[ -n "$LAN" ]] || { [[ "$SITE" == khaynjo ]] && LAN=1 || LAN=0; }
if [[ "$LAN" == 1 ]]; then BIND=0.0.0.0; else BIND=127.0.0.1; fi

listening() { (exec 3<>"/dev/tcp/127.0.0.1/$1") 2>/dev/null; }

# alive <pidfile> <emulator|api>: true while the pid file names the process this script started —
# running, still the session leader start_bg made, and still that program (a PID left behind by a
# crash or reboot and since given to another program is not taken for it, so nothing else is
# ever signalled).
alive() {
  local pidf=$1 kind=$2 pid stat sid cmd
  [[ -s "$pidf" ]] || return 1
  pid="$(cat "$pidf")"
  [[ "$pid" =~ ^[0-9]+$ ]] || return 1
  kill -0 "$pid" 2>/dev/null || return 1
  [[ -r "/proc/$pid/stat" ]] || return 0
  stat="$(cat "/proc/$pid/stat" 2>/dev/null)" || return 1
  stat="${stat##*) }"                # drop "pid (comm) ": state ppid pgrp session …
  read -r _ _ _ sid _ <<< "$stat"
  [[ "$sid" == "$pid" ]] || return 1
  cmd="$(tr '\0' ' ' < "/proc/$pid/cmdline" 2>/dev/null)" || return 1
  case "$kind" in
    emulator) [[ " $cmd " == *" emulators:start "* && " $cmd " == *" --project $PROJECT "* ]] ;;
    api) [[ "$cmd" == "$API_BIN "* ]] ;;
    *) return 1 ;;
  esac
}

# What this `up` started itself, in order; stopped again if the start fails or is interrupted
# part-way (things that were already running before it are left alone), and written to
# $DEV_STACK_RECORD when it succeeds.
RUN_STARTED=()

# KEY=VALUE lines of an env file, read as plain text — never run as shell code, so a value like
# GOTIGIN SOFTWARE & HARDWARE PRIVATE LIMITED stays one value. One pair of surrounding quotes is
# dropped. Values are never printed (the file holds keys).
load_env_file() {
  local line key val n=0
  while IFS= read -r line || [[ -n "$line" ]]; do
    n=$((n + 1))
    line="${line%$'\r'}"
    [[ "$line" =~ ^[[:space:]]*(#.*)?$ ]] && continue
    [[ "$line" =~ ^[[:space:]]*(export[[:space:]]+)?([A-Za-z_][A-Za-z0-9_]*)=(.*)$ ]] \
      || die "$1 line $n is not KEY=VALUE"
    key="${BASH_REMATCH[2]}"
    val="${BASH_REMATCH[3]}"
    if [[ "$val" =~ ^\"(.*)\"[[:space:]]*$ || "$val" =~ ^\'(.*)\'[[:space:]]*$ ]]; then
      val="${BASH_REMATCH[1]}"
    fi
    export "$key=$val"
  done < "$1"
}

# start_bg <pidfile> <logfile> <dir> <cmd…>: run in its own session (so stopping it stops its
# children too) and record the session leader's PID.
start_bg() {
  local pidf=$1 log=$2 dir=$3
  shift 3
  ( cd "$dir" && exec setsid bash -c 'echo $$ > "$0"; exec "$@"' "$pidf" "$@" ) >"$log" 2>&1 </dev/null &
  local i
  for i in $(seq 1 50); do [[ -s "$pidf" ]] && return 0; sleep 0.1; done
  die "could not start $*"
}

stop_bg() { # <pidfile> <emulator|api> <name>
  local pidf=$1 kind=$2 name=$3 pid i
  if ! alive "$pidf" "$kind"; then
    [[ -e "$pidf" ]] && note "$name was not running (removed its old pid file)"
    rm -f "$pidf"
    return 0
  fi
  pid="$(cat "$pidf")"
  kill -TERM -- "-$pid" 2>/dev/null || kill -TERM "$pid" 2>/dev/null || true
  # The emulator saves its accounts on the way out; give it time.
  for i in $(seq 1 150); do kill -0 "$pid" 2>/dev/null || break; sleep 0.1; done
  kill -0 "$pid" 2>/dev/null && kill -KILL -- "-$pid" 2>/dev/null || true
  rm -f "$pidf"
  note "stopped $name"
  return 0
}

DB_CONTAINER="${PRODUCT}-cloud-db"
MAIL_CONTAINER="${PRODUCT}-cloud-mailpit"
STARTED="$DEV/started-containers"   # the compose containers `down` may stop (this script started them)

running() { [[ "$(docker inspect -f '{{.State.Running}}' "$1" 2>/dev/null)" == true ]]; }

stop_container() { # <name>: stop one container this script started, and forget it
  local c=$1
  docker stop "$c" >/dev/null 2>&1 && note "stopped $c (data kept)" || true
  if [[ -f "$STARTED" ]]; then
    grep -vx "$c" "$STARTED" > "$STARTED.tmp" || true
    mv -f "$STARTED.tmp" "$STARTED"
  fi
}

# The product's own docker compose database and Mailpit (./khaynjo-dev's data for khaynjo).
compose_up() {
  local c
  for c in "$DB_CONTAINER" "$MAIL_CONTAINER"; do
    if ! running "$c"; then
      grep -qx "$c" "$STARTED" 2>/dev/null || echo "$c" >> "$STARTED"
      RUN_STARTED+=("container:$c")
    fi
  done
  if ! (cd "$SVC" && docker compose up -d db mailpit) >"$DEV/compose.log" 2>&1; then
    tail -20 "$DEV/compose.log" >&2
    die "docker compose up failed in $SVC (log: $DEV/compose.log)"
  fi
  local i
  for i in $(seq 1 120); do
    docker exec "$DB_CONTAINER" pg_isready -U "$PRODUCT" -d "${PRODUCT}_cloud" >/dev/null 2>&1 && return 0
    sleep 0.5
  done
  die "Postgres ($DB_CONTAINER) never became ready"
}

# The API applies its pending migrations at start. If ANY migration file version is missing
# from _sqlx_migrations (not only when max(version) lags), dump first. Write *.partial, require
# the standard pg_dump trailer, then rename — a truncated dump must never look complete.
backup_before_migrations() {
  local disk_vers db_vers missing f partial v
  mapfile -t disk_vers < <(ls "$SVC/migrations" | sed -n 's/^0*\([0-9][0-9]*\)_.*\.sql$/\1/p' | sort -n | uniq)
  mapfile -t db_vers < <(docker exec "$DB_CONTAINER" psql -U "$PRODUCT" -d "${PRODUCT}_cloud" -Atc \
    'select version from _sqlx_migrations order by version' 2>/dev/null || true)
  missing=()
  for v in "${disk_vers[@]}"; do
    [[ " ${db_vers[*]} " == *" $v "* ]] || missing+=("$v")
  done
  (( ${#missing[@]} )) || return 0
  mkdir -p "$DEV/db-backups"
  chmod 700 "$DEV/db-backups"
  f="$DEV/db-backups/${PRODUCT}_cloud_$(date -u +%Y%m%dT%H%M%SZ)_before-missing-${missing[0]}.sql"
  partial="$f.partial"
  rm -f "$partial" "$f"
  if ! (umask 077; docker exec "$DB_CONTAINER" pg_dump -U "$PRODUCT" -d "${PRODUCT}_cloud" > "$partial") \
      || [[ ! -s "$partial" ]] \
      || ! grep -q -- '-- PostgreSQL database dump complete' "$partial"; then
    rm -f "$partial"
    die "could not back up the database before migrations — not starting the API"
  fi
  mv -f "$partial" "$f"
  note "database missing migration version(s): ${missing[*]} — backup: $f"
}

# wait_ready <url> <seconds> <grep pattern> <pidfile> <kind>: until the URL answers with the
# pattern; gives up early if the process has gone.
wait_ready() {
  local url=$1 secs=$2 pat=$3 pidf=$4 kind=$5 i body
  for i in $(seq 1 $((secs * 4))); do
    body="$(curl -fs --max-time 2 "$url" 2>/dev/null || true)"
    [[ "$body" =~ $pat ]] && return 0
    alive "$pidf" "$kind" || return 1
    sleep 0.25
  done
  return 1
}

dev_host() {
  if [[ -n "${DEV_HOST:-}" ]]; then echo "$DEV_HOST"; return; fi
  [[ "$BIND" == 0.0.0.0 ]] || { echo 127.0.0.1; return; }
  local ip=""
  ip="$(ip -4 route get 1.1.1.1 2>/dev/null | awk '{for (i=1;i<=NF;i++) if ($i=="src") {print $(i+1); exit}}' || true)"
  case "$ip" in
    10.*|172.1[6-9].*|172.2[0-9].*|172.3[0-1].*|192.168.*) echo "$ip" ;;
    *) echo 127.0.0.1 ;;
  esac
}

emulator_up() {
  if alive "$EMU_PID" emulator; then note "Auth Emulator already running on :$AUTH_PORT"; return 0; fi
  local p
  for p in "$AUTH_PORT" "$HUB_PORT" "$LOG_PORT"; do
    if listening "$p"; then
      die "port $p is already used by another program; stop it first (this script only stops what it started)"
    fi
  done
  local fb="${FIREBASE_BIN:-$(command -v firebase || true)}"
  [[ -n "$fb" ]] || die "firebase CLI not found — install it once: npm install -g firebase-tools"
  mkdir -p "$DEV/emulator" "$DEV/firebase-cli-config"
  cat > "$DEV/emulator/firebase.json" <<EOF
{
  "emulators": {
    "auth": { "host": "$BIND", "port": $AUTH_PORT },
    "hub": { "host": "127.0.0.1", "port": $HUB_PORT },
    "logging": { "host": "127.0.0.1", "port": $LOG_PORT },
    "ui": { "enabled": false },
    "singleProjectMode": true
  }
}
EOF
  local args=(emulators:start --only auth --project "$PROJECT" --config firebase.json --export-on-exit data)
  if [[ -f "$DEV/emulator/data/firebase-export-metadata.json" ]]; then args+=(--import data); fi
  rm -f "$EMU_PID"         # not alive, so whatever it named is not ours; start_bg waits for a new one
  RUN_STARTED+=(emulator)  # before the start: an interrupt just after it must still stop it
  start_bg "$EMU_PID" "$DEV/emulator.log" "$DEV/emulator" \
    env -u GOOGLE_APPLICATION_CREDENTIALS XDG_CONFIG_HOME="$DEV/firebase-cli-config" CI=1 \
    NO_UPDATE_NOTIFIER=1 METADATA_SERVER_DETECTION=none "$fb" "${args[@]}"
  if ! wait_ready "http://127.0.0.1:$AUTH_PORT/" 90 '"ready": *true' "$EMU_PID" emulator; then
    tail -30 "$DEV/emulator.log" >&2
    die "Auth Emulator did not become ready on :$AUTH_PORT (log: $DEV/emulator.log)"
  fi
  note "Auth Emulator ready: http://127.0.0.1:$AUTH_PORT (project $PROJECT, listening on $BIND)"
}

# The API's environment: .env.development, then everything that keeps it local.
api_env_and_start() {
  local envf="$SVC/.env.development" adv
  load_env_file "$envf"
  local mode key tok
  mode="$(echo "${BILLING_MODE:-sandbox}" | tr '[:upper:]' '[:lower:]')"
  key="${PADDLE_API_KEY:-}"
  tok="${PADDLE_CLIENT_TOKEN:-}"
  [[ "$mode" == "live" || "$mode" == "production" ]] && die "REFUSE: BILLING_MODE=$BILLING_MODE in $envf — dev billing is sandbox only"
  [[ -n "$key" && "$key" != *sdbx* ]] && die "REFUSE: PADDLE_API_KEY in $envf is not a sandbox (sdbx) key"
  [[ -n "$tok" && "$tok" != test_* ]] && die "REFUSE: PADDLE_CLIENT_TOKEN in $envf is not a sandbox (test_) token"
  # Exact match: this product's compose DB only (user, host, port, db name).
  [[ "${DATABASE_URL:-}" =~ ^postgres(ql)?://$PRODUCT:[^@/?]*@(127\.0\.0\.1|localhost):$DB_PORT/${PRODUCT}_cloud$ ]] \
    || die "REFUSE: DATABASE_URL in $envf must be postgres://$PRODUCT:***@(127.0.0.1|localhost):$DB_PORT/${PRODUCT}_cloud"
  adv="$(dev_host)"
  export HOST="$BIND" PORT="$API_PORT" BILLING_MODE=sandbox BILLING_ENABLED=1
  if [[ "${DEV_BILLING:-mock}" == paddle ]]; then
    note "WARNING: DEV_BILLING=paddle — Paddle sandbox shares the seller account with deployed APIs; purchases may land in production RDS. Prefer mock (default)."
    export BILLING_DEFAULT_PROVIDER=paddle BILLING_ALLOW_MOCK=0
  else
    export BILLING_DEFAULT_PROVIDER=mock BILLING_ALLOW_MOCK=1
  fi
  # Always Mailpit in this stack (SMTP URL below); never leave MAIL_ENABLED off by accident.
  export MAIL_ENABLED=1 RUST_LOG="${RUST_LOG:-info}"
  export FIREBASE_PROJECT_ID="$PROJECT" FIREBASE_AUTH_EMULATOR_HOST="127.0.0.1:$AUTH_PORT"
  unset DEV_AUTH_BYPASS
  export PUBLIC_API_BASE="http://$adv:$API_PORT"
  export BILLING_SUCCESS_URL="http://$adv:$SITE_PORT/account?billing=success"
  export BILLING_CANCEL_URL="http://$adv:$SITE_PORT/account?billing=cancel"
  export MAIL_SMTP_URL="smtp://127.0.0.1:$SMTP_PORT" MAIL_ACCOUNT_URL="http://$adv:$SITE_PORT/account"
  # No AWS in dev: even a code path that wanted AWS finds no credentials.
  unset AWS_PROFILE AWS_DEFAULT_PROFILE AWS_ACCESS_KEY_ID AWS_SECRET_ACCESS_KEY AWS_SESSION_TOKEN
  export AWS_EC2_METADATA_DISABLED=true AWS_CONFIG_FILE=/dev/null AWS_SHARED_CREDENTIALS_FILE=/dev/null
  start_bg "$API_PID" "$DEV/api.log" "$SVC" "$API_BIN"
}

api_up() {
  [[ -n "$PRODUCT" ]] || return 0
  local envf="$SVC/.env.development"
  [[ -f "$envf" ]] || die "missing $envf — copy $SVC/.env.example and fill in SANDBOX Paddle keys"
  if alive "$API_PID" api; then note "$PRODUCT-cloud API already running on :$API_PORT"; return 0; fi
  listening "$API_PORT" && die "port $API_PORT is already used by another program; stop it first"
  command -v docker >/dev/null || die "docker is needed for the dev database and Mailpit"
  compose_up
  note "dev database ($DB_CONTAINER) and Mailpit http://127.0.0.1:$MAIL_UI_PORT ready"
  # Debug build on purpose: only debug builds accept emulator sign-ins, and they never use SES.
  if ! (cd "$SVC" && cargo build -q) >"$DEV/api-build.log" 2>&1; then
    tail -40 "$DEV/api-build.log" >&2
    die "cargo build failed in $SVC (log: $DEV/api-build.log)"
  fi
  backup_before_migrations
  rm -f "$API_PID"
  RUN_STARTED+=(api)       # before the start: an interrupt just after it must still stop it
  ( api_env_and_start )
  if ! wait_ready "http://127.0.0.1:$API_PORT/healthz" 60 '"ok": *true' "$API_PID" api; then
    tail -30 "$DEV/api.log" >&2
    die "$PRODUCT-cloud API did not become healthy on :$API_PORT (log: $DEV/api.log)"
  fi
  note "$PRODUCT-cloud API ready: http://127.0.0.1:$API_PORT (listening on $BIND; sandbox billing, Mailpit mail, emulator sign-in)"
}

up() {
  mkdir -p "$DEV"
  emulator_up
  api_up
}

# stop_items <item…>: stop api / emulator / container:<name> items, newest first.
stop_items() {
  local i item
  for (( i = $# ; i >= 1; i-- )); do
    item="${!i}"
    case "$item" in
      api) stop_bg "$API_PID" api "$PRODUCT-cloud API" ;;
      emulator) stop_bg "$EMU_PID" emulator "Auth Emulator" ;;
      container:*) stop_container "${item#container:}" ;;
    esac
  done
}

# EXIT trap of `up`: if it did not finish (an error, Ctrl+C, a kill), stop what this run started,
# newest first. Things that were already running before it are not touched.
undo_failed_up() {
  local rc=$? i
  (( rc == 0 )) && return 0
  (( ${#RUN_STARTED[@]} )) || return 0
  trap '' INT HUP PIPE
  echo "dev-stack ($SITE): start did not finish — stopping what this start had started" >&2
  # Started an instant ago: give a process the moment it needs to write its pid file.
  for i in $(seq 1 20); do [[ -s "$EMU_PID" || -s "$API_PID" ]] && break; sleep 0.1; done
  stop_items "${RUN_STARTED[@]}" || true
}

down() {
  trap '' INT HUP PIPE
  [[ -n "$PRODUCT" ]] && stop_bg "$API_PID" api "$PRODUCT-cloud API" || true
  stop_bg "$EMU_PID" emulator "Auth Emulator" || true
  # Containers that were already running before `up` (say, ./khaynjo-dev's) are left running.
  if [[ -n "$PRODUCT" && -s "$STARTED" ]] && command -v docker >/dev/null; then
    local c
    while read -r c; do
      [[ -n "$c" ]] || continue
      docker stop "$c" >/dev/null 2>&1 && note "stopped $c (data kept)" || true
    done < "$STARTED" || true
  fi
  rm -f "$STARTED"
}

# Stop only what one `up` (run with DEV_STACK_RECORD=<file>) started.
stop_recorded() {
  trap '' INT HUP PIPE
  local f="${1:-}" items=() line
  [[ -n "$f" && -f "$f" ]] || return 0
  while IFS= read -r line; do [[ -n "$line" ]] && items+=("$line"); done < "$f"
  (( ${#items[@]} )) || return 0
  stop_items "${items[@]}" || true
}

status() {
  local s
  s=$(alive "$EMU_PID" emulator && echo "running (pid $(cat "$EMU_PID"))" || echo stopped)
  echo "Auth Emulator :$AUTH_PORT ($PROJECT): $s"
  if [[ -n "$PRODUCT" ]]; then
    s=$(alive "$API_PID" api && echo "running (pid $(cat "$API_PID"))" || echo stopped)
    echo "$PRODUCT-cloud API :$API_PORT: $s"
    echo "$DB_CONTAINER: $(running "$DB_CONTAINER" && echo running || echo stopped)"
    echo "Mailpit ($MAIL_CONTAINER): $(running "$MAIL_CONTAINER" && echo "http://127.0.0.1:$MAIL_UI_PORT" || echo stopped)"
  fi
}

# One flock per site so two concurrent `up`/`down`s cannot race (untracked API).
# status/help skip the lock. Re-exec under flock once DEV is known.
if [[ -z "${DEV_STACK_LOCKED:-}" && "$CMD" != status && "$CMD" != -h && "$CMD" != --help ]]; then
  mkdir -p "$DEV"
  # --close: drop the lock fd before running so long-lived children (emulator/API)
  # do not inherit it and keep the lock forever after `up` exits.
  exec env DEV_STACK_LOCKED=1 flock --close "$DEV/dev-stack.lock" "$0" "$@"
fi

case "$CMD" in
  up)
    trap undo_failed_up EXIT
    trap 'exit 130' INT TERM
    up
    if [[ -n "${DEV_STACK_RECORD:-}" ]] && (( ${#RUN_STARTED[@]} )); then
      printf '%s\n' "${RUN_STARTED[@]}" >> "$DEV_STACK_RECORD"
    fi
    trap - EXIT INT TERM
    ;;
  down) down ;;
  stop-recorded) stop_recorded "${3:-}" ;;
  status) status ;;
  -h|--help) sed -n '2,42p' "$0" ;;
  *) sed -n '5,11p' "$0" >&2; exit 2 ;;
esac
