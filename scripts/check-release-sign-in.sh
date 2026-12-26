#!/usr/bin/env bash
# Fail when a Khaynjo release package was built without Google sign-in.
#
# A release build takes Google's Desktop client id from the git-ignored
# local/khaynjo-desktop-client-secret.json (apps/khaynjo/build.rs). A build
# that can't see that file (a fresh worktree, another PC) still builds, but
# the lock screen has no "Continue with Google" (found 2026-12-26 in the
# 1.0.11 rebuild). The client id ends in ".apps.googleusercontent.com" and
# sits in the app's code as text, so look for it there.
#
#   scripts/check-release-sign-in.sh dist/khaynjo-android/khaynjo.aab \
#     dist/khaynjo-android/kumkaj-khaynjo.apk dist/Khaynjo-1.0.11.msix \
#     dist/khaynjo-windows/kumkaj-khaynjo.exe
#
# .aab / .apk: every lib*.so of the app; .msix: kumkaj-khaynjo.exe inside;
# anything else (an .exe, a Linux binary): the file itself.
set -euo pipefail
NEEDLE='.apps.googleusercontent.com'
[[ $# -gt 0 ]] || { echo "usage: $0 <package>..." >&2; exit 2; }
bad=0
has_needle() { LC_ALL=C grep -a -c -F "$NEEDLE" >/dev/null; }
for pkg in "$@"; do
  if [[ ! -f "$pkg" ]]; then
    echo "FAIL: $pkg not found" >&2; bad=1; continue
  fi
  found=0
  case "$pkg" in
    *.aab|*.apk)
      libs=$(unzip -Z1 "$pkg" | grep -E '(^|/)lib/[^/]+/libkumkaj[^/]*\.so$|(^|/)lib/[^/]+/libmakepad[^/]*\.so$|(^|/)lib/[^/]+/lib[^/]*khaynjo[^/]*\.so$' || true)
      [[ -n "$libs" ]] || libs=$(unzip -Z1 "$pkg" | grep -E '(^|/)lib/[^/]+/[^/]+\.so$' || true)
      if [[ -z "$libs" ]]; then echo "FAIL: $pkg holds no native library" >&2; bad=1; continue; fi
      missing=""
      while IFS= read -r lib; do
        if unzip -p "$pkg" "$lib" | has_needle; then found=1; else
          # Only the app's own library carries it; other .so files are fine without.
          case "$lib" in *kumkaj*|*khaynjo*|*makepad*) missing+=" $lib" ;; esac
        fi
      done <<< "$libs"
      if [[ -n "$missing" ]]; then found=0; echo "  no Google client id in:$missing" >&2; fi
      ;;
    *.msix)
      unzip -p "$pkg" kumkaj-khaynjo.exe | has_needle && found=1 ;;
    *)
      has_needle < "$pkg" && found=1 ;;
  esac
  if [[ "$found" -eq 1 ]]; then
    echo "OK: Google sign-in built into $pkg"
  else
    echo "FAIL: no Google sign-in in $pkg (local/khaynjo-desktop-client-secret.json not seen by the build)" >&2
    bad=1
  fi
done
exit "$bad"
