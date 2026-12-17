#!/usr/bin/env bash
# Build the same release wasm tree deploy uses, stage it under public/, and
# serve on http://127.0.0.1:8012 — so you can catch layout/cache/content bugs
# before Firebase (no hosting cost).
#
#   ./sites/khaynjo/scripts/preview-web.sh
#   ./sites/khaynjo/scripts/preview-web.sh --no-build   # re-serve last public/
#   ./sites/khaynjo/scripts/preview-web.sh --no-serve   # stage public/ only (for cloud/scripts/dev-up.sh)
#
# Serves on 0.0.0.0 so phones / other tills on the LAN can open http://<LAN_IP>:8012.
# Faster iteration (debug wasm, hot rebuild): ./sites/khaynjo/scripts/run-web.sh
# Native window (fastest): ./sites/khaynjo/scripts/run-desktop.sh
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../../.." && pwd)"
SITE="$ROOT/sites/khaynjo"
OUT="$SITE/public"
WASM_PKG="$ROOT/target/makepad-wasm-app/release/khaynjo-site"
PORT="${PORT:-8012}"
DO_BUILD=1
DO_SERVE=1

lan_ip() {
  local ip=""
  if command -v ip >/dev/null 2>&1; then
    ip="$(ip -4 route get 1.1.1.1 2>/dev/null | awk '{for (i=1;i<=NF;i++) if ($i=="src") {print $(i+1); exit}}' || true)"
  fi
  case "$ip" in
    10.*|172.1[6-9].*|172.2[0-9].*|172.3[0-1].*|192.168.*) echo "$ip" ;;
  esac
}

for arg in "$@"; do
  case "$arg" in
    --no-build) DO_BUILD=0 ;;
    --no-serve) DO_SERVE=0 ;;
    -h|--help)
      sed -n '2,16p' "$0"
      exit 0
      ;;
    *)
      echo "Unknown arg: $arg" >&2
      exit 1
      ;;
  esac
done

# A port already in use (another preview or run-web of this site, or any other program) is
# refused, never taken — checked before any build.
if (exec 3<>"/dev/tcp/127.0.0.1/$PORT") 2>/dev/null; then
  echo "error: port $PORT is already in use (another preview of this site?) — stop that first" >&2
  exit 1
fi

if [[ "$DO_BUILD" -eq 1 ]]; then
  echo "1/3 Build Makepad wasm (khaynjo-site, release, --no-threads)"
  (
    cd "$ROOT"
    # -Z trim-paths: panic locations and file!() say /rustc/<hash>/library/…,
    # /cargo/registry/<id>/<crate>-<version>/… or a workspace-relative path,
    # never $HOME/.rustup or $HOME/.cargo (cargo-makepad sets RUSTFLAGS itself;
    # arguments after `build` reach cargo as they are).
    cargo run -q --manifest-path vendor/makepad-full/tools/cargo_makepad/Cargo.toml -- \
      wasm --no-threads --strip build -p khaynjo-site --release \
      -Z trim-paths --config 'profile.release.trim-paths="object"'
  )
  if [[ ! -f "$WASM_PKG/index.html" || ! -f "$WASM_PKG/khaynjo-site.wasm" ]]; then
    echo "error: wasm package incomplete at $WASM_PKG" >&2
    exit 1
  fi

  echo "2/3 Stage $OUT (= wasm + static shell + public catalogue, same as deploy)"
  # The Full Template's photo shelf (static/v1/catalogue/public/items) is
  # gitignored and synced from apps/khaynjo/assets/items. Without it a dev
  # app pointed at this preview gets a 404 behind the template and says
  # "Template not found". Deploy runs the same staging.
  "$ROOT/apps/khaynjo/scripts/publish-catalogue.sh"
  rm -rf "$OUT"
  mkdir -p "$OUT"
  # cargo-makepad writes a .br twin beside every file; Firebase Hosting
  # compresses on its own and never serves those.
  rsync -a --delete --exclude='*.br' "$WASM_PKG/" "$OUT/"
  rsync -a "$SITE/static/" "$OUT/"
  # Language packs (site i18n): the wasm and site-i18n.js fetch /i18n/<code>.tsv.
  mkdir -p "$OUT/i18n"
  cp "$SITE"/translations/*.tsv "$OUT/i18n/"
  "$SITE/scripts/patch-web-shell.sh" "$OUT/index.html"
  # Fonts: only the characters this site draws (the repo keeps them whole).
  "$SITE/scripts/subset-fonts.sh" "$OUT"

  PREVIEW="$SITE/static/media/link-preview.jpg"
  if [[ ! -f "$PREVIEW" ]]; then
    echo "error: missing sites/khaynjo/static/media/link-preview.jpg — run sites/khaynjo/scripts/make-link-preview.sh" >&2
    exit 1
  fi
  PREVIEW_V="$(sha256sum "$PREVIEW" | cut -c1-10)"
  PREVIEW_URL="https://khaynjo.com/media/link-preview.jpg?v=$PREVIEW_V"

  PRIVACY_MD="$ROOT/apps/khaynjo/docs/PRIVACY.md"
  PRIVACY_TMPL="$SITE/privacy-template.html"
  if [[ ! -f "$PRIVACY_MD" ]]; then
    echo "error: missing $PRIVACY_MD" >&2
    exit 1
  fi
  if ! command -v pandoc >/dev/null 2>&1; then
    echo "error: pandoc required to present privacy at /privacy" >&2
    exit 1
  fi
  mkdir -p "$OUT/privacy"
  pandoc "$PRIVACY_MD" \
    -f markdown \
    -t html5 \
    --template="$PRIVACY_TMPL" \
    --metadata title="Privacy — Khaynjo" \
    -V lang=en \
    -V preview_v="$PREVIEW_V" \
    -o "$OUT/privacy/index.html"
  cp "$PRIVACY_MD" "$OUT/privacy.md"
  echo "Presented /privacy from $PRIVACY_MD"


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
  echo "Presented /cancellation from $CANCELLATION_MD"


  # Cache-bust og/twitter image on secondary shells (same sha10 as home).
  for secondary in privacy terms cancellation photo-credits account shop; do
    f="$OUT/$secondary/index.html"
    [[ -f "$f" ]] || continue
    sed -i -E "s#(https://khaynjo\.com/media/link-preview\.jpg)(\?v=[0-9a-f]+)?\"#\1?v=$PREVIEW_V\"#g" "$f"
  done

  BUILD_ID="preview-$(date -u +%Y%m%d%H%M%S)"
  # The secondary pages load their own scripts and styles (/js, /css) by
  # fixed names: give them the same build id (as deploy-firebase.sh does).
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
  HEAD_INJECT="$(sed -e "s|__BUILD_ID__|$BUILD_ID|g" -e "s|__PREVIEW_URL__|$PREVIEW_URL|g" "$SITE/shell/head.html")"
  # Lang + signed-in Logout menu (Makepad chips open these via #lang / #authmenu).
  BODY_INJECT='        <link rel="stylesheet" href="./css/auth-nav.css?v='"$BUILD_ID"'">
        <script src="./js/lang-nav.js?v='"$BUILD_ID"'" defer></script>
        <script src="./js/auth-nav.js?v='"$BUILD_ID"'" defer></script>
        <noscript><p>Khaynjo — restaurant operating system. <a href="/privacy">Privacy</a> · <a href="/terms">Terms</a> · <a href="/cancellation">Cancellation</a> · <a href="/photo-credits">Photo credits</a> · <a href="https://play.google.com/store/apps/details?id=com.khaynjo">Get it on Google Play</a></p></noscript>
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
  echo "Staged build-id=$BUILD_ID"
else
  if [[ ! -f "$OUT/index.html" ]]; then
    echo "error: $OUT missing — run without --no-build first" >&2
    exit 1
  fi
  # Keep JS bundles in step with client/ even when skipping a wasm rebuild.
  rsync -a "$SITE/static/js/" "$OUT/js/"
fi

if [[ "$DO_SERVE" -eq 0 ]]; then
  echo "3/3 Skipped serve (--no-serve). Tree ready at $OUT"
  exit 0
fi

LAN="$(lan_ip || true)"
echo "3/3 Serve $OUT on 0.0.0.0:${PORT}/ (Ctrl+C to stop)"
echo "    http://127.0.0.1:${PORT}/"
[[ -n "${LAN:-}" ]] && echo "    http://${LAN}:${PORT}/  ← LAN (phone / other till)"
echo "    Open in a private window if an old tab still looks cached."
# On private LAN / loopback, account.js + firebase-init.js auto-use Auth Emulator + local API.
# Dev = complete local: this site's Firebase Auth Emulator (and product API/DB/Mailpit)
# via scripts/dev-stack.sh runs while this server does; pages served here sign in only there
# and load no Analytics. When this script stops (Ctrl+C, or a TERM to it), it stops only what
# its own start started — an emulator that was already running keeps running.
# DEV_STACK=0 serves the files alone (then nothing can sign in).
if [[ "${DEV_STACK:-1}" != "0" ]]; then
  mkdir -p "$SITE/.dev"
  STACK_RECORD="$SITE/.dev/started-by-$$"
  : > "$STACK_RECORD"
  trap '"$ROOT/scripts/dev-stack.sh" khaynjo stop-recorded "$STACK_RECORD"; rm -f "$STACK_RECORD"' EXIT
  trap 'exit 130' INT TERM
  DEV_STACK_RECORD="$STACK_RECORD" "$ROOT/scripts/dev-stack.sh" khaynjo up
fi
# The server runs as a child, so a TERM to this script (not only Ctrl+C) stops it and the stack.
cargo run -q --manifest-path "$ROOT/Cargo.toml" -p serve-dir -- "$OUT" --bind 0.0.0.0 --port "$PORT" &
SERVER=$!
trap 'kill -TERM "$SERVER" 2>/dev/null || true; exit 130' INT TERM
wait "$SERVER"
