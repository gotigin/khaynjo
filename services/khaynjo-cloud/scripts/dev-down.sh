#!/usr/bin/env bash
# Stop a Khaynjo local stack left running (same as ./khaynjo-dev stop). Stops only what the
# stack started; Docker volumes (your dev data) are kept.
set -euo pipefail
WS="$(cd "$(dirname "$0")/../../.." && pwd)"
exec "$WS/scripts/dev-stack.sh" khaynjo down
