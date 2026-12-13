#!/usr/bin/env bash
# Khaynjo local/LAN stack (no AWS) — kept for old notes; the one command is ./khaynjo-dev.
#   ./scripts/dev-up.sh          # Paddle sandbox checkout (pay / cancel / decline)
#   ./scripts/dev-up.sh --mock   # unpaid mock only (API smoke; no payment UI)
# Runs sites/khaynjo/scripts/preview-web.sh: site + Auth Emulator + this API + the compose
# database + Mailpit, all stopped again by Ctrl+C.
set -euo pipefail
WS="$(cd "$(dirname "$0")/../../.." && pwd)"
case "${1:-}" in
  "" | --paddle) exec "$WS/khaynjo-dev" up ;;
  --mock) exec "$WS/khaynjo-dev" mock ;;
  -h | --help) sed -n '2,6p' "$0" ;;
  *) echo "Unknown arg: $1" >&2; exit 1 ;;
esac
