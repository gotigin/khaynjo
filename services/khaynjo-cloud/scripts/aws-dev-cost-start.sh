#!/usr/bin/env bash
# Prefer: ../../khaynjo-dev aws-up
set -euo pipefail
cd "$(dirname "$0")"
# shellcheck disable=SC1091
source ./aws-idle.sh
khaynjo_aws_idle_start
