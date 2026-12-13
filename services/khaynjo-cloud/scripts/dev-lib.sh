# Shared helper for the Khaynjo cloud smoke scripts. The day-to-day local stack is ./khaynjo-dev
# (scripts/dev-stack.sh); smokes run against throwaway services (scripts/throwaway-services.sh),
# never the dev database.
# shellcheck shell=bash

# A smoke run starts its own API on PORT; refuse rather than kill whatever already listens
# there (the dev stack uses 18080 too).
khaynjo_require_free_port() {
  if (exec 3<>"/dev/tcp/127.0.0.1/$1") 2>/dev/null; then
    echo "port $1 is in use (a running ./khaynjo-dev? stop it: ./khaynjo-dev stop) — or set PORT=<free port>" >&2
    exit 1
  fi
}
