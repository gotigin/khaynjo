#!/usr/bin/env bash
# Curl shareable URLs and require full OG + Twitter + canonical + 1200×630 JPEG.
# Homes and static shells must expose tags in the first HTML (no wasm).
#
#   ./scripts/check-link-previews.sh            # the live site (khaynjo.com)
#   ./scripts/check-link-previews.sh --local    # local preview ports (see RESULTS)
#
# Exit 1 if any required tag or image dimension fails.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
UA='facebookexternalhit/1.1 (+http://www.facebook.com/externalhit_uatext.php)'
MODE=live
if [[ "${1:-}" == "--local" ]]; then MODE=local; fi

REQ_PROP=(og:title og:description og:url og:image og:image:width og:image:height og:image:alt og:type og:site_name)
REQ_NAME=(twitter:card twitter:title twitter:description twitter:image twitter:image:alt)

# site|path|base-url
paths_live() {
  cat <<'EOF'
khaynjo.com|/|https://khaynjo.com
khaynjo.com|/privacy|https://khaynjo.com
khaynjo.com|/terms|https://khaynjo.com
khaynjo.com|/account|https://khaynjo.com
khaynjo.com|/shop|https://khaynjo.com
khaynjo.com|/cancellation|https://khaynjo.com
khaynjo.com|/photo-credits|https://khaynjo.com
EOF
}

# Local preview ports match local/web-quality-20261122/RESULTS.md
paths_local() {
  cat <<'EOF'
khaynjo|/|http://127.0.0.1:8012
EOF
}

image_dims() {
  local url="$1" tmp
  tmp="$(mktemp --suffix=.img)"
  if ! curl -fsSL -A "$UA" --max-time 20 "$url" -o "$tmp"; then
    rm -f "$tmp"
    echo "fetch-fail"
    return
  fi
  if command -v magick >/dev/null 2>&1; then
    magick identify -format '%wx%h' "$tmp" 2>/dev/null || echo "identify-fail"
  elif command -v identify >/dev/null 2>&1; then
    identify -format '%wx%h' "$tmp" 2>/dev/null || echo "identify-fail"
  else
    echo "no-identify"
  fi
  rm -f "$tmp"
}

fail=0
ok=0
rows=()
if [[ "$MODE" == local ]]; then
  mapfile -t rows < <(paths_local)
else
  mapfile -t rows < <(paths_live)
fi

echo "check-link-previews ($MODE)"
echo

for row in "${rows[@]}"; do
  IFS='|' read -r site path base <<<"$row"
  url="${base}${path}"
  html="$(curl -sL -A "$UA" --max-time 20 -w '\n__HTTP__:%{http_code}' "$url" || true)"
  code="$(sed -n 's/^__HTTP__://p' <<<"$html" | tail -1)"
  body="$(sed '/^__HTTP__:/d' <<<"$html")"
  miss=()
  if [[ "$code" != "200" ]]; then
    echo "FAIL $url  HTTP $code"
    fail=$((fail + 1))
    continue
  fi
  grep -qi 'name="description"' <<<"$body" || miss+=(description)
  grep -qi 'rel="canonical"' <<<"$body" || miss+=(canonical)
  for t in "${REQ_PROP[@]}"; do
    grep -qiE "property=\"$t\"" <<<"$body" || miss+=("$t")
  done
  for t in "${REQ_NAME[@]}"; do
    grep -qiE "name=\"$t\"" <<<"$body" || miss+=("$t")
  done
  if grep -qiE 'property="og:image" content="(/|\./)' <<<"$body"; then
    miss+=(relative-og-image)
  fi
  img="$(grep -oiE 'property="og:image"[[:space:]]+content="[^"]+"' <<<"$body" | head -1 | sed 's/.*content="//;s/"$//' || true)"
  dims="n/a"
  if [[ -n "$img" ]]; then
    # Local pages may point at production image URLs — still check that URL.
    dims="$(image_dims "$img")"
    if [[ "$dims" != "1200x630" ]]; then
      miss+=("image-dims:$dims")
    fi
  else
    miss+=(no-og-image-url)
  fi
  if ((${#miss[@]})); then
    echo "FAIL $url  missing: ${miss[*]}  img=$img"
    fail=$((fail + 1))
  else
    echo "OK   $url  ($dims)"
    ok=$((ok + 1))
  fi
done

echo
echo "ok=$ok fail=$fail"
if (( fail > 0 )); then
  exit 1
fi
