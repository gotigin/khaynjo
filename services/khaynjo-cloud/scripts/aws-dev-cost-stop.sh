#!/usr/bin/env bash
# Pausing the live API is refused. This used to scale it to 0.
set -euo pipefail
cd "$(dirname "$0")"
# shellcheck disable=SC1091
source ./aws-idle.sh
khaynjo_aws_idle_stop
