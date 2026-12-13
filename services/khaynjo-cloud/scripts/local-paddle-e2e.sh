#!/usr/bin/env bash
# Isolated local/LAN Paddle sandbox E2E — thin wrapper around default dev-up.
# Prefer from workspace root: ./khaynjo-dev
set -euo pipefail
cd "$(dirname "$0")"
exec ./dev-up.sh
