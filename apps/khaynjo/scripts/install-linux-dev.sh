#!/usr/bin/env bash
# Install Khaynjo Dev (debug app id) on Linux.
# Rebuilds dist/khaynjo-linux-dev/ from the current tree, then installs it.
# Use this script — do not pass --dev to install-linux.sh by hand.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")" && pwd)"
exec "$ROOT/install-linux.sh" --dev "$@"
