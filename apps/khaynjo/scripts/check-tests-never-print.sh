#!/usr/bin/env bash
# Kept for old links: the check is workspace-wide now (scripts/check-tests-never-print.sh).
exec "$(cd "$(dirname "$0")/../../.." && pwd)/scripts/check-tests-never-print.sh" khaynjo "$@"
