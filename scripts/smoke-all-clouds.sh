#!/usr/bin/env bash
# Run billing mock smoke for Khaynjo's cloud (local Docker Postgres).
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
fail=0
for product in khaynjo; do
  echo "########## ${product}-cloud ##########"
  if ! (cd "$ROOT/services/${product}-cloud" && ./scripts/local-smoke.sh); then
    echo "FAIL ${product}-cloud"
    fail=1
  fi
done
if [[ "$fail" -ne 0 ]]; then
  echo "SMOKE-ALL FAILED"
  exit 1
fi
echo "SMOKE-ALL PASSED (1 cloud, mock-only local harness)"
