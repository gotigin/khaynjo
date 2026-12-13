#!/usr/bin/env bash
# Owner rule (2026-12-10): dev = complete local, deploy = complete production — for every site and
# app. Static checks that the five Kumkaj sites and the four cloud APIs keep the two apart.
# No network, no servers, nothing started.
#
#   scripts/check-dev-prod-split.sh
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
STACK="$ROOT/scripts/dev-stack.sh"
fail=0
bad() { echo "FAIL $*"; fail=1; }

# 1. The rule every site page uses (local page → local services; real domain → production only).
node "$ROOT/sites/_shared/client/dev-mode.test.mjs" >/dev/null || bad "sites/_shared/client/dev-mode.test.mjs"

stack_port() { # <site> <VAR>: the port scripts/dev-stack.sh gives that site
  sed -n "s/^ *$1) .*[ ;]$2=\([0-9]*\).*/\1/p" "$STACK" | head -1
}

# 2. Each site: one switch (client/site-env.js), its ports match the dev stack, firebase-init uses
#    it, Analytics never on a local page, no endpoint hard-coded anywhere else, bundles rebuilt.
for site in kumkaj khaynjo moklanjo kirano tabiyat; do
  env="$ROOT/sites/$site/client/site-env.js"
  init="$ROOT/sites/$site/client/firebase-init.js"
  if [[ ! -f "$env" ]]; then bad "$site: client/site-env.js missing"; continue; fi
  auth="$(sed -nE 's/.*authEmulatorOrigin\((SITE, *)?([0-9]+)\).*/\2/p' "$env")"
  [[ -n "$auth" && "$auth" == "$(stack_port "$site" AUTH_PORT)" ]] \
    || bad "$site: Auth Emulator port in site-env.js (${auth:-none}) ≠ dev-stack.sh ($(stack_port "$site" AUTH_PORT))"
  api="$(sed -nE 's/.*cloudApiBase\((SITE, *)?"[^"]*", *([0-9]+)\).*/\2/p' "$env")"
  [[ "$api" == "$(stack_port "$site" API_PORT)" ]] \
    || bad "$site: cloud API port in site-env.js (${api:-none}) ≠ dev-stack.sh ($(stack_port "$site" API_PORT))"

  grep -q 'from "./site-env.js"' "$init" || bad "$site: firebase-init.js does not import ./site-env.js"
  grep -q 'connectAuthEmulator(auth, AUTH_EMULATOR' "$init" || bad "$site: firebase-init.js does not connect the Auth Emulator"
  if grep -q 'getAnalytics(' "$init"; then
    grep -q 'if (!LOCAL_DEV)' "$init" || bad "$site: Analytics in firebase-init.js is not limited to the real domain (!LOCAL_DEV)"
  fi
  for f in "$ROOT/sites/$site/client/"*.js; do
    [[ "$f" == "$env" ]] && continue
    grep -q 'initializeApp(\|getAnalytics(' "$f" && [[ "$f" != "$init" ]] \
      && bad "$site: $(basename "$f") starts Firebase/Analytics itself (only firebase-init.js may)"
    hits="$(grep -nE 'https?://api\.|identitytoolkit|securetoken|:9099|(127\.0\.0\.1|localhost):[0-9]{4}' "$f" | grep -vE '^[0-9]+: *//' || true)"
    [[ -z "$hits" ]] || bad "$site: endpoint outside site-env.js in $(basename "$f"): $hits"
  done

  # preview-web.sh serves static/js as it is (deploy rebuilds): it must be built from these sources.
  grep -q "$auth" "$ROOT/sites/$site/static/js/firebase-init.js" \
    || bad "$site: static/js/firebase-init.js is not built from client/ (no :$auth) — run npm run build in sites/$site"
  if [[ -n "$api" ]]; then
    grep -q "$api" "$ROOT/sites/$site/static/js/account.js" \
      || bad "$site: static/js/account.js is not built from client/ (no :$api) — run npm run build in sites/$site"
  fi
  # Every local server whose pages load firebase-init.js must start the stack (else a dead
  # emulator sign-in popup). run-web.sh of kumkaj/moklanjo/kirano/tabiyat serves the bare wasm
  # package (no firebase-init.js); khaynjo's patches it in.
  for s in preview-web.sh run-web.sh; do
    f="$ROOT/sites/$site/scripts/$s"
    [[ -f "$f" ]] || continue
    loads_auth=0
    if [[ "$s" == preview-web.sh ]]; then
      loads_auth=1
    elif grep -q 'patch-web-shell.sh' "$f" \
      && grep -q 'firebase-init' "$ROOT/sites/$site/scripts/patch-web-shell.sh" 2>/dev/null; then
      loads_auth=1
    fi
    if [[ "$loads_auth" == 1 ]]; then
      grep -q 'dev-stack.sh" '"$site"' up' "$f" || bad "$site: $s serves pages with Firebase Auth but does not start the local stack"
    fi
  done
done

# 3. Cloud APIs: emulator sign-ins and the smoke-test bypass only in debug builds; a debug build
#    never sends mail through SES.
for p in khaynjo moklanjo kirano tabiyat; do
  src="$ROOT/services/$p-cloud/src"
  grep -A2 'if cfg!(debug_assertions)' "$src/auth.rs" | grep -q 'FIREBASE_AUTH_EMULATOR_HOST' \
    || bad "$p-cloud: emulator tokens are not limited to debug builds (src/auth.rs)"
  grep -A2 'if cfg!(debug_assertions)' "$src/auth.rs" | grep -q 'DEV_AUTH_BYPASS' \
    || bad "$p-cloud: DEV_AUTH_BYPASS is not limited to debug builds (src/auth.rs)"
  # The one call of send_ses must come right after the debug-build early return.
  [[ "$(grep -cE '^[[:space:]]*send_ses\(' "$src/mail.rs")" == 1 ]] \
    && grep -B5 -E '^[[:space:]]*send_ses\(' "$src/mail.rs" | grep -A2 'if cfg!(debug_assertions)' | grep -q 'return Ok(())' \
    || bad "$p-cloud: a debug build could send mail through SES (src/mail.rs)"
done

# 4. Dev scripts: stop only what they started (no kill by name or port), no unpinned downloads.
hits="$(grep -nE '^[^#]*(pkill -f|killall|fuser -k|firebase-tools@latest)' \
  "$ROOT/scripts/"*.sh "$ROOT/sites/"*/scripts/*.sh "$ROOT/services/"*/scripts/*.sh "$ROOT/khaynjo-dev" 2>/dev/null || true)"
[[ -z "$hits" ]] || bad "dev scripts kill by name/port or download tools: $hits"
grep -qE '^[^#]*khaynjo_aws_idle_(stop|start)' <(sed -n '/^  up|/,/;;/p' "$ROOT/khaynjo-dev") \
  && bad "khaynjo-dev: starting dev touches AWS"

# 5. Apps: a development build talks only to the local stack, a release build only to production.
#    Every address is in apps/<app>/src/endpoints.rs, picked by cfg(kumkaj_dev) (build.rs sets it
#    for env/development.env only) — never the Cargo debug flag: Android/Windows dev are optimised.
app_endpoints_norm() { # endpoints.rs without Khaynjo-only blocks, product names made generic
  sed -e '/BEGIN khaynjo-only/,/END khaynjo-only/d' "$1" | sed -E \
    -e 's/khaynjo\.com|moklanjo\.com|kirano\.shop|tabiyat\.shop/DOMAIN/g' \
    -e 's/KHAYNJO|MOKLANJO|KIRANO|TABIYAT/PRODUCT/g' \
    -e 's/Khaynjo|Moklanjo|Kirano|Tabiyat/Product/g' \
    -e 's/khaynjo|moklanjo|kirano|tabiyat/product/g'
}
for app in khaynjo moklanjo kirano tabiyat; do
  dir="$ROOT/apps/$app"
  ep="$dir/src/endpoints.rs"
  case "$app" in
    khaynjo) dom='khaynjo\.com' ;; moklanjo) dom='moklanjo\.com' ;;
    kirano) dom='kirano\.shop' ;; tabiyat) dom='tabiyat\.shop' ;;
  esac
  if [[ ! -f "$ep" ]]; then bad "$app: src/endpoints.rs missing"; continue; fi
  # Production / Meta addresses only in endpoints.rs. Not counted: comment lines and user-facing
  # text (locale.rs `"key" => "…"` rows, layout tip/text/body/empty_text) — translated, not dialled.
  hits="$(grep -rnE --include='*.rs' "googleapis\.com|api\.$dom|https://$dom/(account|shop|v1/catalogue)|graph\.facebook\.com" "$dir/src" \
    | grep -vF "$ep:" \
    | grep -vE '^[^:]+:[0-9]+:[[:space:]]*//' \
    | grep -vE '^[^:]+:[0-9]+:[[:space:]]*"[A-Za-z0-9_.-]+"[[:space:]]*=>[[:space:]]*"' \
    | grep -vE '^[^:]+:[0-9]+:[[:space:]]*(tip|text|body|empty_text):[[:space:]]*"' || true)"
  [[ -z "$hits" ]] || bad "$app: production endpoint outside src/endpoints.rs: $hits"
  # One awk, no pipe: `grep | grep -q` under pipefail can lose a hit (SIGPIPE on the first grep).
  awk '!/^[[:space:]]*\/\// && /debug_assertions/ {hit = 1} END {exit !hit}' "$ep" \
    && bad "$app: src/endpoints.rs uses debug_assertions — the switch is cfg(kumkaj_dev) (Android/Windows dev builds are optimised)"
  { grep -q '^#\[cfg(kumkaj_dev)\]' "$ep" && grep -q '^#\[cfg(not(kumkaj_dev))\]' "$ep"; } \
    || bad "$app: src/endpoints.rs does not pick its addresses by cfg(kumkaj_dev)"
  grep -q 'cargo:rustc-cfg=kumkaj_dev' "$dir/build.rs" || bad "$app: build.rs never sets cfg(kumkaj_dev)"
  # The dev build's ports are the dev stack's; production.env names no development key.
  for key in AUTH API SITE; do
    want="$(stack_port "$app" "${key}_PORT")"
    got="$(sed -n "s/^[[:space:]]*KUMKAJ_DEV_${key}_PORT=\([0-9]*\)[[:space:]]*$/\1/p" "$dir/env/development.env" | tail -1)"
    [[ -n "$want" && "$got" == "$want" ]] \
      || bad "$app: KUMKAJ_DEV_${key}_PORT in env/development.env (${got:-none}) ≠ dev-stack.sh (${want:-none})"
  done
  grep -qE '^[[:space:]]*(export[[:space:]]+)?KUMKAJ_DEV_' "$dir/env/production.env" \
    && bad "$app: env/production.env sets a KUMKAJ_DEV_* key (a release build holds no dev host or port)"
  # Scripts: only the dev scripts choose a dev host; none kills by name.
  for s in "$dir/scripts/"*.sh; do
    case "$(basename "$s")" in dev.sh | android-dev.sh | windows-dev.sh) continue ;; esac
    grep -qE '^[^#]*KUMKAJ_DEV_HOST=' "$s" && bad "$app: $(basename "$s") sets KUMKAJ_DEV_HOST (only dev builds have a dev host)"
  done
  hits="$(grep -nE '^[^#]*(pkill -f|killall|fuser -k)' "$dir/scripts/"*.sh 2>/dev/null || true)"
  [[ -z "$hits" ]] || bad "$app: scripts kill by name/port: $hits"
done
ref="$ROOT/apps/khaynjo/src/endpoints.rs"
for app in moklanjo kirano tabiyat; do
  ep="$ROOT/apps/$app/src/endpoints.rs"
  [[ -f "$ep" && -f "$ref" ]] || continue
  cmp -s <(app_endpoints_norm "$ref") <(app_endpoints_norm "$ep") \
    || bad "$app: src/endpoints.rs differs from apps/khaynjo/src/endpoints.rs beyond the product name: $(diff <(app_endpoints_norm "$ref") <(app_endpoints_norm "$ep") | head -4 | tr '\n' ' ')"
done

# 6. authDomain in each firebase-init.js must be listed in SITE.productionHosts (site-env.js).
for site in kumkaj khaynjo moklanjo kirano tabiyat; do
  init="$ROOT/sites/$site/client/firebase-init.js"
  env="$ROOT/sites/$site/client/site-env.js"
  [[ -f "$init" && -f "$env" ]] || continue
  domain="$(sed -nE 's/.*authDomain:[[:space:]]*"([^"]+)".*/\1/p' "$init" | head -1)"
  [[ -n "$domain" ]] || { bad "$site: firebase-init.js has no authDomain"; continue; }
  grep -qE "productionHosts:[[:space:]]*\[[^]]*\"$domain\"" "$env" \
    || grep -q "\"$domain\"" "$env" \
    || bad "$site: authDomain $domain is not in SITE.productionHosts (client/site-env.js)"
done

# 7. Smoke scripts must never touch the owner's compose DB ports (5433–5436).
for f in "$ROOT/services/"*-cloud/scripts/local-smoke.sh \
         "$ROOT/services/"*-cloud/scripts/local-mail-smoke.sh \
         "$ROOT/services/"*-cloud/scripts/shop-smoke.sh; do
  [[ -f "$f" ]] || continue
  hits="$(grep -nE '543[3-6]|[a-z]+-cloud-db|docker compose' "$f" | grep -vE '^[0-9]+:[[:space:]]*#' || true)"
  [[ -z "$hits" ]] || bad "$(basename "$(dirname "$(dirname "$f")")")/$(basename "$f"): references compose DB ports/containers: $hits"
done

# 8. Previews that start the stack must stop only what they recorded (stop-recorded).
for site in kumkaj khaynjo moklanjo kirano tabiyat; do
  f="$ROOT/sites/$site/scripts/preview-web.sh"
  grep -q 'dev-stack.sh" '"$site"' up' "$f" || continue
  grep -q 'stop-recorded' "$f" || bad "$site: preview-web.sh starts the stack but does not use stop-recorded"
done

# 9. Static HTML with absolute production site URLs must load local-links.js (rewrites on local pages).
for site in kumkaj khaynjo moklanjo kirano tabiyat; do
  while IFS= read -r -d '' f; do
    if grep -qE 'https://(kumkaj\.com|moklanjo\.com|khaynjo\.com|kirano\.shop|tabiyat\.shop|wadhu\.com|gotigin\.com|ghalbol\.com)' "$f" \
      && ! grep -q 'local-links\.js' "$f"; then
      bad "$site: $(echo "$f" | sed "s#$ROOT/sites/$site/##") has production hrefs without local-links.js"
    fi
  done < <(find "$ROOT/sites/$site/static" -name '*.html' -print0 2>/dev/null)
done

if [[ "$fail" -ne 0 ]]; then
  echo "check-dev-prod-split: FAILED"
  exit 1
fi
echo "check-dev-prod-split: ok (5 sites, 4 cloud APIs, 4 apps, dev scripts)"
