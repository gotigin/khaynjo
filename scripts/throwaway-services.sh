#!/usr/bin/env bash
# Throwaway Postgres and Mailpit for smoke tests: fresh containers whose data lives in memory and
# is gone when they stop — never the owner's dev databases (services/<product>-cloud docker
# compose), so a smoke run can neither migrate nor fill them.
#
#   scripts/throwaway-services.sh postgres <name> <user> <db>   start; prints the DATABASE_URL
#   scripts/throwaway-services.sh mailpit <name>                start; prints "<smtp port> <ui port>"
#   scripts/throwaway-services.sh stop <name>                   stop (and remove) it
#
# Containers are named throwaway-<name>, labelled gotigin.throwaway=1, published on 127.0.0.1
# only, on a free port, and removed when stopped (--rm). `stop` touches only a container with
# that name and label.
set -euo pipefail

die() { echo "throwaway-services: $*" >&2; exit 1; }
listening() { (exec 3<>"/dev/tcp/127.0.0.1/$1") 2>/dev/null; }
free_port() { # first free port from <from>
  local p=$1
  while listening "$p"; do p=$((p + 1)); (( p < $1 + 200 )) || die "no free port near $1"; done
  echo "$p"
}
ours() { [[ "$(docker inspect -f '{{index .Config.Labels "gotigin.throwaway"}}' "$1" 2>/dev/null)" == 1 ]]; }

cmd="${1:-}"
name="${2:-}"
[[ "$name" =~ ^[a-z0-9][a-z0-9-]*$ ]] || { sed -n '6,8p' "$0" >&2; exit 2; }
c="throwaway-$name"
command -v docker >/dev/null || die "docker is needed"

case "$cmd" in
  postgres)
    user="${3:?user}" db="${4:?db}"
    docker container inspect "$c" >/dev/null 2>&1 && die "$c already exists (stop it first: $0 stop $name)"
    port="$(free_port 55500)"
    docker run -d --rm --name "$c" --label gotigin.throwaway=1 -p "127.0.0.1:$port:5432" \
      --tmpfs /var/lib/postgresql/data:rw -e POSTGRES_USER="$user" -e POSTGRES_PASSWORD=throwaway \
      -e POSTGRES_DB="$db" postgres:16-alpine >/dev/null || die "could not start $c"
    # The image starts a temporary server for its init scripts, then the real one: wait for a
    # query to work over TCP, as the API will connect.
    for _ in $(seq 1 120); do
      if docker exec "$c" psql -h 127.0.0.1 -U "$user" -d "$db" -Atc 'select 1' >/dev/null 2>&1; then
        echo "postgres://$user:throwaway@127.0.0.1:$port/$db"
        exit 0
      fi
      sleep 0.5
    done
    docker stop "$c" >/dev/null 2>&1 || true
    die "$c never became ready"
    ;;
  mailpit)
    docker container inspect "$c" >/dev/null 2>&1 && die "$c already exists (stop it first: $0 stop $name)"
    smtp="$(free_port 1125)"
    ui="$(free_port 8125)"
    docker run -d --rm --name "$c" --label gotigin.throwaway=1 -p "127.0.0.1:$smtp:1025" -p "127.0.0.1:$ui:8025" \
      -e MP_SMTP_AUTH_ACCEPT_ANY=1 -e MP_SMTP_AUTH_ALLOW_INSECURE=1 axllent/mailpit:v1.21 >/dev/null \
      || die "could not start $c"
    for _ in $(seq 1 60); do
      if curl -fs --max-time 1 "http://127.0.0.1:$ui/api/v1/info" >/dev/null 2>&1; then
        echo "$smtp $ui"
        exit 0
      fi
      sleep 0.25
    done
    docker stop "$c" >/dev/null 2>&1 || true
    die "$c never became ready"
    ;;
  stop)
    docker container inspect "$c" >/dev/null 2>&1 || exit 0
    ours "$c" || die "$c is not a throwaway container — left alone"
    docker stop "$c" >/dev/null 2>&1 || true
    ;;
  *) sed -n '6,8p' "$0" >&2; exit 2 ;;
esac
