#!/usr/bin/env bash
# Turn the live Khaynjo API back on if an older dev start had set it to 0.
# This file must not pause that API.
# shellcheck shell=bash

khaynjo_aws_pick_profile() {
  export AWS_DEFAULT_REGION="${AWS_DEFAULT_REGION:-ap-south-1}"
  local p
  for p in "${AWS_PROFILE:-}" default gotigin; do
    [[ -z "$p" ]] && continue
    if AWS_PROFILE="$p" aws sts get-caller-identity >/dev/null 2>&1; then
      export AWS_PROFILE="$p"
      return 0
    fi
  done
  return 1
}

# Pausing the live API is not allowed. Older ./khaynjo-dev used to call this on every start.
khaynjo_aws_idle_stop() {
  echo "Refusing: the live Khaynjo API is not paused from dev." >&2
  return 1
}

khaynjo_aws_idle_start() {
  local root cluster service count
  root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
  if [[ -f "$root/local/aws-gotigin/ap-south-1.env" ]]; then
    set -a; source "$root/local/aws-gotigin/ap-south-1.env"; set +a
  fi
  cluster="${ECS_CLUSTER:-khaynjo-cloud}"
  service="${ECS_SERVICE:-khaynjo-cloud}"
  count="${ECS_DESIRED_COUNT:-1}"
  khaynjo_aws_pick_profile || {
    echo "AWS: not logged in. Run: aws login   (region ap-south-1)" >&2
    return 1
  }
  aws ecs update-service --cluster "$cluster" --service "$service" --desired-count "$count" \
    --query 'service.{name:serviceName,desired:desiredCount,running:runningCount}' --output table
  echo "Hosted API: https://api.khaynjo.com/healthz (may take a minute)"
}
