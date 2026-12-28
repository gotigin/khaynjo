#!/usr/bin/env bash
# Build the Makepad khaynjo-site (wasm) + static shell (privacy,
# terms, Analytics) and deploy ONE tree to Firebase Hosting → khaynjo.com.
#
# One-time: npm i -g firebase-tools && firebase login
# Domain: Firebase Console → Hosting → add khaynjo.com (project khaynjo-2b2a2)
#
#   ./sites/khaynjo/scripts/deploy-firebase.sh
#   ./sites/khaynjo/scripts/deploy-firebase.sh --dry-run
#   ./sites/khaynjo/scripts/deploy-firebase.sh --i-approve-firebase-deploy  # owner-approved upload
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../../.." && pwd)"
SITE="$ROOT/sites/khaynjo"
OUT="$SITE/public"
WASM_PKG="$ROOT/target/makepad-wasm-app/release/khaynjo-site"
DRY=0

# This site's own Firebase project: the default in .firebaserc, read here and
# always passed to firebase. Without --project the CLI uses whatever
# `firebase use` last set for this folder — on 2026-11-21 that was a sibling
# site's project on four of the five Kumkaj sites.
PROJECT="$(sed -n 's/.*"default"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' "$SITE/.firebaserc" 2>/dev/null | head -1)"
if [[ -z "$PROJECT" ]]; then
  echo "error: no default project in ${SITE#"$ROOT"/}/.firebaserc" >&2
  exit 1
fi
if [[ -n "${FIREBASE_PROJECT:-}" && "$FIREBASE_PROJECT" != "$PROJECT" ]]; then
  echo "error: FIREBASE_PROJECT=$FIREBASE_PROJECT is not this site's project ($PROJECT)" >&2
  exit 1
fi

for arg in "$@"; do
  case "$arg" in
    --dry-run) DRY=1 ;;
    --i-approve-firebase-deploy) ;;  # handled by require_firebase_deploy_approval
    -h|--help)
      sed -n '2,12p' "$0"
      exit 0
      ;;
    *)
      echo "Unknown arg: $arg" >&2
      exit 1
      ;;
  esac
done

# Dev = complete local, deploy = complete production: refuse to deploy if the local/production
# switch is broken (scripts/check-dev-prod-split.sh — static, no network; also run on --dry-run).
"$ROOT/scripts/check-dev-prod-split.sh"


# Firebase Hosting uploads burn quota — require owner approval (docs/WEBSITES.md).
# shellcheck source=../../../scripts/require-firebase-deploy-approval.sh
source "$ROOT/scripts/require-firebase-deploy-approval.sh"
require_firebase_deploy_approval "$DRY" "$@"

# A real upload changes the live site, so it comes from main (docs/BRANCHES.md).
# --dry-run builds and stages from any branch.
if [[ "$DRY" != "1" ]]; then
  # shellcheck source=../../../scripts/require-main-branch.sh
  source "$ROOT/scripts/require-main-branch.sh"
  require_main_branch "$ROOT" "A khaynjo.com deploy"
fi


export PATH="${HOME}/.local/bin:${PATH}"

if [[ ! -d "$ROOT/vendor/makepad/widgets" ]]; then
  echo "error: vendor/makepad missing — run ./scripts/setup-makepad.sh" >&2
  exit 1
fi
if ! command -v firebase >/dev/null 2>&1; then
  echo "error: firebase CLI not found (npm i -g firebase-tools)" >&2
  exit 1
fi

echo "1/4 Bundle Firebase Analytics + Auth → static/js/firebase-init.js + account.js"
(
  cd "$SITE"
  if [[ ! -d node_modules/firebase ]]; then
    npm install
  fi
  npm run build
)

echo "2/4 Build Makepad wasm (khaynjo-site, release, --no-threads)"
(
  cd "$ROOT"
  # -Z trim-paths: panic locations and file!() say /rustc/<hash>/library/…,
  # /cargo/registry/<id>/<crate>-<version>/… or a workspace-relative path,
  # never $HOME/.rustup or $HOME/.cargo (cargo-makepad sets RUSTFLAGS itself;
  # arguments after `build` reach cargo as they are).
  cargo run -q --manifest-path vendor/makepad-full/tools/cargo_makepad/Cargo.toml -- \
    wasm --no-threads --strip --brotli build -p khaynjo-site --release \
    -Z trim-paths --config 'profile.release.trim-paths="object"'
)

if [[ ! -f "$WASM_PKG/index.html" || ! -f "$WASM_PKG/khaynjo-site.wasm" ]]; then
  echo "error: wasm package incomplete at $WASM_PKG" >&2
  exit 1
fi

echo "3/4 Stage Firebase public/ = wasm package + static shell"
rm -rf "$OUT"
mkdir -p "$OUT"
# Makepad package (index.html, wasm, makepad_platform/, resources/, …)
# cargo-makepad writes a .br twin beside every file; Firebase Hosting
# compresses on its own and never serves those.
rsync -a --delete --exclude='*.br' "$WASM_PKG/" "$OUT/"
# Site static shell overlays (terms, js, media, css)
rsync -a "$SITE/static/" "$OUT/"
# Language packs (site i18n): the wasm and site-i18n.js fetch /i18n/<code>.tsv.
mkdir -p "$OUT/i18n"
cp "$SITE"/translations/*.tsv "$OUT/i18n/"
"$SITE/scripts/patch-web-shell.sh" "$OUT/index.html"
# App update file (apps/khaynjo/scripts/make-update-manifest.sh): the apps
# read /updates/latest.json. A deploy replaces the whole site, so without
# dist/updates the apps would stop hearing about new versions.
UPDATES="${KHAYNJO_UPDATES_DIR:-$ROOT/dist/updates}"
if [[ -f "$UPDATES/latest.json" && -f "$UPDATES/latest.json.sig" ]]; then
  rsync -a --exclude='.*' "$UPDATES/" "$OUT/updates/"
  echo "  app update file: $(jq -r '[.latest | to_entries[] | .key + " " + .value.version] | join(", ")' "$UPDATES/latest.json" 2>/dev/null || echo present)"
elif [[ -z "${KHAYNJO_DEPLOY_NO_UPDATES:-}" ]]; then
  echo "error: no app update file in $UPDATES (run apps/khaynjo/scripts/make-update-manifest.sh," >&2
  echo "       or set KHAYNJO_DEPLOY_NO_UPDATES=1 to deploy without one)" >&2
  exit 1
fi
# Fonts: only the characters this site draws (the repo keeps them whole).
"$SITE/scripts/subset-fonts.sh" "$OUT"

# Same PRIVACY.md the app embeds — formatted presentation (not source view).
PRIVACY_MD="$ROOT/apps/khaynjo/docs/PRIVACY.md"
PRIVACY_TMPL="$SITE/privacy-template.html"
if [[ ! -f "$PRIVACY_MD" ]]; then
  echo "error: missing $PRIVACY_MD" >&2
  exit 1
fi
if ! command -v pandoc >/dev/null 2>&1; then
  echo "error: pandoc required to present PRIVACY.md at /privacy" >&2
  exit 1
fi
PREVIEW="$SITE/static/media/link-preview.jpg"
if [[ ! -f "$PREVIEW" ]]; then
  echo "error: missing sites/khaynjo/static/media/link-preview.jpg — run sites/khaynjo/scripts/make-link-preview.sh" >&2
  exit 1
fi
PREVIEW_V="$(sha256sum "$PREVIEW" | cut -c1-10)"
PREVIEW_URL="https://khaynjo.com/media/link-preview.jpg?v=$PREVIEW_V"
mkdir -p "$OUT/privacy"
pandoc "$PRIVACY_MD" \
  -f markdown \
  -t html5 \
  --template="$PRIVACY_TMPL" \
  --metadata title="Privacy — Khaynjo" \
  -V lang=en \
  -V preview_v="$PREVIEW_V" \
  -o "$OUT/privacy/index.html"
# Keep the source file available, but /privacy is the formatted page.
cp "$PRIVACY_MD" "$OUT/privacy.md"
echo "Presented /privacy from apps/khaynjo/docs/PRIVACY.md (formatted HTML + privacy.md source)"

# Same CANCELLATION.md pattern as privacy — formatted presentation.
CANCELLATION_MD="$ROOT/apps/khaynjo/docs/CANCELLATION.md"
CANCELLATION_TMPL="$SITE/cancellation-template.html"
if [[ ! -f "$CANCELLATION_MD" ]]; then
  echo "error: missing $CANCELLATION_MD" >&2
  exit 1
fi
if [[ ! -f "$CANCELLATION_TMPL" ]]; then
  echo "error: missing $CANCELLATION_TMPL" >&2
  exit 1
fi
mkdir -p "$OUT/cancellation"
pandoc "$CANCELLATION_MD" \
  -f markdown \
  -t html5 \
  --template="$CANCELLATION_TMPL" \
  --metadata title="Cancellation — Khaynjo" \
  -V lang=en \
  -V preview_v="$PREVIEW_V" \
  -o "$OUT/cancellation/index.html"
cp "$CANCELLATION_MD" "$OUT/cancellation.md"
echo "Presented /cancellation from apps/khaynjo/docs/CANCELLATION.md"


# Cache-bust og/twitter image on secondary shells (same sha10 as home).
for secondary in privacy terms cancellation photo-credits account shop; do
  f="$OUT/$secondary/index.html"
  [[ -f "$f" ]] || continue
  sed -i -E "s#(https://khaynjo\.com/media/link-preview\.jpg)(\?v=[0-9a-f]+)?\"#\1?v=$PREVIEW_V\"#g" "$f"
done


if [[ ! -f "$OUT/js/firebase-init.js" ]]; then
  echo "error: missing $OUT/js/firebase-init.js" >&2
  exit 1
fi
if [[ ! -f "$OUT/js/account.js" ]]; then
  echo "error: missing $OUT/js/account.js" >&2
  exit 1
fi
if [[ ! -f "$OUT/account/index.html" ]]; then
  echo "error: missing $OUT/account/index.html" >&2
  exit 1
fi
# Google Play links here for account deletion (PLAY_DATA_SAFETY.md).
if [[ ! -f "$OUT/account/delete/index.html" ]]; then
  echo "error: missing $OUT/account/delete/index.html" >&2
  exit 1
fi
if [[ ! -f "$OUT/privacy/index.html" ]]; then
  echo "error: privacy page missing after pandoc" >&2
  exit 1
fi
if [[ ! -f "$OUT/cancellation/index.html" ]]; then
  echo "error: cancellation page missing after pandoc" >&2
  exit 1
fi

# Crawl/Analytics shell on the Makepad index (same document as the canvas).
# Cache-bust query so browsers fetch new wasm/JS after each deploy (filenames
# stay stable; HTML is already max-age=0).
BUILD_ID="$(date -u +%Y%m%d%H%M%S)-$(git -C "$ROOT" rev-parse --short HEAD 2>/dev/null || echo local)"
# The secondary pages load their own scripts and styles (/js, /css) by
# fixed names: give them the same build id, so a page from this deploy
# never runs with a copy a browser or proxy kept from the last one.
for secondary in privacy terms cancellation photo-credits account shop; do
  f="$OUT/$secondary/index.html"
  [[ -f "$f" ]] || continue
  sed -i -E "s#((src|href)=\"/(js|css)/[A-Za-z0-9._-]+\.(js|css))(\?v=[^\"]*)?\"#\1?v=$BUILD_ID\"#g" "$f"
done
INDEX="$OUT/index.html"
TMP="$OUT/index.html.tmp"
# Title, description and link-preview tags live in shell/head.html (one copy
# for deploy and preview). Crawlers and chat apps read this HTML only — they
# never run the wasm.
# PREVIEW_URL already set above (sha10 of link-preview.jpg).
HEAD_INJECT="$(sed -e "s|__BUILD_ID__|$BUILD_ID|g" -e "s|__PREVIEW_URL__|$PREVIEW_URL|g" "$SITE/shell/head.html")"
# Lang picker + signed-in Logout menu (Makepad chips; #lang / #authmenu).
BODY_INJECT='        <link rel="stylesheet" href="./css/auth-nav.css?v='"$BUILD_ID"'">
        <script src="./js/lang-nav.js?v='"$BUILD_ID"'" defer></script>
        <script src="./js/auth-nav.js?v='"$BUILD_ID"'" defer></script>
        <noscript><p>Khaynjo — restaurant operating system: orders, kitchen tickets and bills on your own devices, working without internet. Signing in on this site (Google, Microsoft, GitHub or email) is used only to manage your account and your Khaynjo Cloud shop. <a href="/privacy">Privacy</a> · <a href="/terms">Terms</a> · <a href="/cancellation">Cancellation</a> · <a href="/photo-credits">Photo credits</a> · <a href="https://play.google.com/store/apps/details?id=com.khaynjo">Get it on Google Play</a></p></noscript>
    </body>'
awk -v head="$HEAD_INJECT" -v body="$BODY_INJECT" -v bid="$BUILD_ID" '
  BEGIN { done_title=0; done_body=0 }
  /<title>khaynjo-site<\/title>/ && !done_title {
    print head
    done_title=1
    next
  }
  {
    gsub(/\.\/makepad_platform\/web_gl\.js/, "./makepad_platform/web_gl.js?v=" bid)
    gsub(/\.\/khaynjo-site\.wasm/, "./khaynjo-site.wasm?v=" bid)
  }
  /<\/body>/ && !done_body {
    print body
    done_body=1
    next
  }
  { print }
  END {
    if (!done_title) exit 2
    if (!done_body) exit 3
  }
' "$INDEX" > "$TMP"
mv "$TMP" "$INDEX"
printf '%s\n' "$BUILD_ID" > "$OUT/build-id.txt"
echo "Patched $INDEX (title/OG + Analytics + noscript + cache-bust v=$BUILD_ID)"

echo "4/4 firebase deploy --only hosting → $PROJECT"
FB_ARGS=(deploy --only hosting --project "$PROJECT")
(
  cd "$SITE"
  if [[ "$DRY" -eq 1 ]]; then
    firebase "${FB_ARGS[@]}" --dry-run
  else
    firebase "${FB_ARGS[@]}"
  fi
)

echo "Done → https://khaynjo.com/ (Makepad wasm + /privacy /terms)"
