#!/usr/bin/env bash
# Shared gate: live deploys come from `main` only (docs/BRANCHES.md).
#
# New work lands on `pre-production`. It reaches `main` only when the owner
# calls the app production ready. So a live deploy (khaynjo.com, the cloud
# image, an app release) is built from a `main` checkout. Building and
# installing on your own PC for testing works from any branch; this gate is
# only for steps that change what customers get.
#
# Source it, then call it before the first step that changes anything live:
#   source "$ROOT/scripts/require-main-branch.sh"
#   require_main_branch "$ROOT" "khaynjo.com deploy"
#
# The owner can override it for one run with KHAYNJO_DEPLOY_ANY_BRANCH=1.

require_main_branch() {
  local root="$1" what="${2:-This deploy}" branch
  if [[ "${KHAYNJO_DEPLOY_ANY_BRANCH:-}" == "1" ]]; then
    echo "warning: KHAYNJO_DEPLOY_ANY_BRANCH=1, skipping the main-branch check" >&2
    return 0
  fi
  # Not a git checkout (an unpacked copy): nothing to check.
  git -C "$root" rev-parse --git-dir >/dev/null 2>&1 || return 0
  branch="$(git -C "$root" symbolic-ref --quiet --short HEAD 2>/dev/null || echo "(detached HEAD)")"
  if [[ "$branch" != "main" ]]; then
    cat >&2 <<MSG
error: $what is live, and live deploys come from main only.
This checkout is on: $branch

  git -C "$root" switch main && git -C "$root" pull

New work goes to pre-production and reaches main only when the owner says the
app is production ready (docs/BRANCHES.md). An urgent fix to something already
live goes to main first, then main is merged back into pre-production.
Owner override for one run: KHAYNJO_DEPLOY_ANY_BRANCH=1
MSG
    exit 1
  fi
}
