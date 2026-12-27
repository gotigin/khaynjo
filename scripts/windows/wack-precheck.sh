#!/usr/bin/env bash
# Static pre-check (Linux) of what the Windows App Certification Kit reads from
# a Kumkaj Windows build, so most WACK failures show up before a Windows box:
#
#   scripts/windows/wack-precheck.sh <app.exe> [<package.msix>]
#
# .exe  — PE32+ x64, GUI subsystem (production), ASLR + high-entropy ASLR + DEP
#         (DYNAMIC_BASE, HIGH_ENTROPY_VA, NX_COMPAT: WACK binary analyzer),
#         a resource section with the application manifest (asInvoker, Windows
#         10/11 supportedOS, PerMonitorV2), version info and an icon
#         (scripts/windows/win_resources.rs).
# .msix — AppxManifest.xml: Identity / Publisher, runFullTrust, desktop
#         MinVersion, every Logo the manifest names is in the package, no
#         debug-only files.
#
# The real run is on Windows: scripts/windows/run-wack.ps1 (DEV.md § Windows
# App Certification Kit). Exit 0 = every check passed.
set -uo pipefail
EXE="${1:?usage: wack-precheck.sh <app.exe> [<package.msix>]}"
MSIX="${2:-}"
fails=0
ok() { echo "PASS  $*"; }
bad() { echo "FAIL  $*"; fails=$((fails + 1)); }

OBJDUMP=$(command -v x86_64-w64-mingw32-objdump || command -v objdump)
[[ -f "$EXE" ]] || { echo "no such exe: $EXE" >&2; exit 2; }
hdr="$("$OBJDUMP" -p "$EXE" 2>/dev/null)"
grep -q 'pei-x86-64\|Magic.*020b' <<<"$hdr" && ok "PE32+ x64" || bad "not a PE32+ x64 image"
for flag in DYNAMIC_BASE HIGH_ENTROPY_VA NX_COMPAT; do
  grep -q "$flag" <<<"$hdr" && ok "DllCharacteristics $flag" || bad "DllCharacteristics lacks $flag"
done
sub=$(grep -m1 '^Subsystem' <<<"$hdr")
case "$sub" in
  *"Windows GUI"*) ok "GUI subsystem" ;;
  *) echo "NOTE  $sub (a dev package keeps the console; production must be GUI)" ;;
esac
"$OBJDUMP" -h "$EXE" | grep -q '\.rsrc' && ok "resource section" || bad "no .rsrc (manifest / version / icon missing — build.rs win_resources)"
strs="$(strings "$EXE")"
grep -q 'requestedExecutionLevel level="asInvoker"' <<<"$strs" && ok "manifest: asInvoker" || bad "manifest: no requestedExecutionLevel asInvoker"
grep -q '8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a' <<<"$strs" && ok "manifest: supportedOS Windows 10/11" || bad "manifest: no Windows 10 supportedOS"
grep -q 'PerMonitorV2' <<<"$strs" && ok "manifest: PerMonitorV2" || bad "manifest: no dpiAwareness"
wstrs="$(strings -el "$EXE")"
for key in CompanyName ProductName FileVersion ProductVersion OriginalFilename; do
  grep -qx "$key" <<<"$wstrs" && ok "version info: $key" || bad "version info: no $key"
done

if [[ -n "$MSIX" ]]; then
  [[ -f "$MSIX" ]] || { bad "no such msix: $MSIX"; MSIX=""; }
fi
if [[ -n "$MSIX" ]]; then
  tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
  if ! unzip -q -o "$MSIX" -d "$tmp" 2>/dev/null; then
    bad "msix is not a readable zip"
  else
    m="$tmp/AppxManifest.xml"
    [[ -f "$m" ]] && ok "AppxManifest.xml" || bad "no AppxManifest.xml"
    [[ -f "$tmp/AppxBlockMap.xml" ]] && ok "AppxBlockMap.xml" || bad "no AppxBlockMap.xml (pack with makemsix)"
    if [[ -f "$m" ]]; then
      grep -q '<Identity[^>]*Name="[^"]\+"[^>]*Publisher="CN=' "$m" && ok "Identity Name + Publisher CN" || bad "Identity without Name / Publisher CN"
      grep -q 'Name="runFullTrust"' "$m" && ok "runFullTrust" || bad "no runFullTrust capability"
      grep -q 'TargetDeviceFamily Name="Windows.Desktop" MinVersion="10\.' "$m" && ok "Windows.Desktop MinVersion 10.x" || bad "no Windows.Desktop TargetDeviceFamily"
      exe_in=$(grep -o 'Executable="[^"]*"' "$m" | head -1 | cut -d'"' -f2 | tr '\\' '/')
      [[ -n "$exe_in" && -f "$tmp/$exe_in" ]] && ok "Executable $exe_in present" || bad "Executable '$exe_in' missing from package"
      while read -r logo; do
        logo=${logo//\\\\/\/}; logo=${logo//\\/\/}
        [[ -z "$logo" ]] && continue
        base="${logo%.*}"; ext="${logo##*.}"
        if compgen -G "$tmp/$base*.$ext" >/dev/null; then ok "logo $logo"; else bad "logo $logo missing"; fi
      done < <(grep -oE '(Logo|Square44x44Logo|Square150x150Logo|Wide310x150Logo)="[^"]+"|<Logo>[^<]+' "$m" | sed -E 's/^[A-Za-z0-9]+="//; s/"$//; s/^<Logo>//' | sort -u)
      if find "$tmp" -iname '*.pdb' | grep -q .; then bad "debug .pdb files in the package"; else ok "no .pdb files"; fi

      # --- WACK tests for packaged desktop (Desktop Bridge) apps -----------
      # learn.microsoft.com/windows/uwp/debug-test-perf/windows-desktop-bridge-app-tests
      # Required: app capabilities, manifest resources, package compliance,
      # platform appropriate files, UAC, security features. Optional ones
      # (signed files, debug configuration, archives, blocked executables)
      # only warn there; here debug configuration fails, the rest are NOTE.

      # Package compliance / App manifest.
      ver=$(grep -o '<Identity[^>]*Version="[^"]*"' "$m" | sed -E 's/.*Version="([^"]*)"/\1/')
      [[ "$ver" =~ ^[0-9]+\.[0-9]+\.[0-9]+\.0$ ]] && ok "Version $ver (revision 0, Store rule)" || bad "Version '$ver' must be a.b.c.0"
      grep -q 'DesktopApplicationPath' "$m" && bad "manifest names DesktopApplicationPath (IPC verification)" || ok "no DesktopApplicationPath (IPC verification)"
      n_ext=$(grep -c '<uap:FileType>' "$m" || true)
      (( n_ext <= 200 )) && ok "file type associations: $n_ext" || bad "too many file type associations ($n_ext)"
      if command -v xmllint >/dev/null 2>&1; then
        xmllint --noout "$m" 2>/dev/null && ok "AppxManifest.xml is well-formed XML" || bad "AppxManifest.xml is not well-formed XML"
      fi

      # App Capabilities test (special use capabilities).
      special=$(grep -oE 'Name="(enterpriseAuthentication|sharedUserCertificates|documentsLibrary)"' "$m" || true)
      [[ -z "$special" ]] && ok "no special-use capabilities" || bad "special-use capabilities: $special"

      # App manifest resources: strings present, trimmed, within limits.
      for tag in DisplayName PublisherDisplayName Description; do
        val=$(grep -o "<$tag>[^<]*</$tag>" "$m" | head -1 | sed -E "s#</?$tag>##g")
        if [[ -z "$val" ]]; then bad "manifest $tag empty"
        elif [[ "$val" != "${val#[[:space:]]}" || "$val" != "${val%[[:space:]]}" ]]; then bad "manifest $tag has leading/trailing space"
        else ok "manifest $tag '$val'"; fi
      done
      dn=$(grep -o 'DisplayName="[^"]*"' "$m" | head -1 | cut -d'"' -f2)
      (( ${#dn} >= 1 && ${#dn} <= 256 )) && ok "VisualElements DisplayName length ${#dn}" || bad "VisualElements DisplayName length ${#dn} (1-256)"
      desc=$(grep -o 'Description="[^"]*"' "$m" | head -1 | cut -d'"' -f2)
      (( ${#desc} >= 1 && ${#desc} <= 2048 )) && ok "VisualElements Description length ${#desc}" || bad "VisualElements Description length ${#desc} (1-2048)"
      sn=$(grep -o 'ShortName="[^"]*"' "$m" | head -1 | cut -d'"' -f2)
      [[ -z "$sn" || ${#sn} -le 40 ]] && ok "tile ShortName length ${#sn}" || bad "tile ShortName longer than 40"
      if grep -q 'ms-resource:' "$m" && [[ ! -f "$tmp/resources.pri" ]]; then bad "ms-resource: strings without resources.pri"; else ok "no localized strings needing resources.pri"; fi

      # App resources validation: each image valid, small enough, right size.
      want_size() {
        case "$1" in
          *Square44x44Logo*) echo 44x44 ;; *Square150x150Logo*) echo 150x150 ;;
          *Wide310x150Logo*) echo 310x150 ;; *StoreLogo*) echo 50x50 ;;
          *SplashScreen*) echo 620x300 ;; *Square310x310Logo*) echo 310x310 ;;
          *Square71x71Logo*) echo 71x71 ;; *) echo "" ;;
        esac
      }
      while IFS= read -r img; do
        f="$tmp/$img"; [[ -f "$f" ]] || continue
        sz=$(stat -c %s "$f")
        (( sz < 204800 )) && ok "$img $sz bytes (< 204800)" || bad "$img is $sz bytes (WACK limit 204800)"
        if command -v identify >/dev/null 2>&1; then
          dim=$(identify -format '%wx%h' "$f" 2>/dev/null) || dim=""
          [[ -n "$dim" ]] || { bad "$img is not a readable image"; continue; }
          w=$(want_size "$img")
          if [[ -n "$w" && "$dim" != "$w" ]]; then bad "$img is $dim, unscaled asset must be $w"; else ok "$img $dim"; fi
          colors=$(identify -format '%k' "$f" 2>/dev/null || echo 0)
          (( colors > 1 )) && ok "$img is not blank ($colors colours)" || bad "$img is a single flat colour (branding)"
        fi
      done < <(find "$tmp/Assets" -type f -name '*.png' 2>/dev/null | sed "s#^$tmp/##")

      # Package compliance / Registry checks: no services or drivers.
      if find "$tmp" -maxdepth 1 -iname 'Registry.dat' -o -maxdepth 1 -iname 'User.dat' | grep -q .; then
        bad "package carries Registry.dat / User.dat (registry checks)"
      else ok "no package registry hives"; fi
      find "$tmp" -iname '*.sys' | grep -q . && bad "kernel driver (.sys) in package" || ok "no drivers (.sys)"

      # Platform appropriate files: every PE in the package matches x64.
      arch=$(grep -o 'ProcessorArchitecture="[^"]*"' "$m" | head -1 | cut -d'"' -f2)
      pe_bad=0; pe_n=0
      while IFS= read -r pe; do
        pe_n=$((pe_n + 1))
        fmt=$("$OBJDUMP" -f "$pe" 2>/dev/null | grep -o 'file format [^ ]*' | awk '{print $3}')
        case "$arch:$fmt" in
          x64:pei-x86-64) ;;
          *) bad "platform file $(basename "$pe"): $fmt in a $arch package"; pe_bad=1 ;;
        esac
      done < <(find "$tmp" -type f \( -iname '*.exe' -o -iname '*.dll' -o -iname '*.ocx' -o -iname '*.cpl' -o -iname '*.scr' -o -iname '*.drv' \))
      (( pe_bad == 0 )) && ok "platform appropriate files: $pe_n PE file(s) all $arch"

      # Windows security features: banned files, private code signing.
      find "$tmp" -iname 'veapicore.js' | grep -q . && bad "banned file veapicore.js" || ok "no banned files"
      keys=$(find "$tmp" -type f \( -iname '*.pfx' -o -iname '*.snk' -o -iname '*.p12' -o -iname '*.pvk' \) | sed "s#^$tmp/##")
      [[ -z "$keys" ]] && ok "no private signing keys (.pfx/.snk/.p12/.pvk)" || bad "private keys in package: $keys"
      find "$tmp" -iname '*.winmd' | grep -q . && echo "NOTE  .winmd present: Windows Runtime metadata validation runs on Windows only" || ok "no .winmd (Windows Runtime metadata test has nothing to check)"

      # Debug configuration (optional in WACK, a fail here): release build,
      # no debug runtimes.
      while IFS= read -r pe; do
        dbg=$("$OBJDUMP" -p "$pe" 2>/dev/null | grep -ioE 'DLL Name: (msvcr[0-9]*d|msvcp[0-9]*d|vcruntime[0-9_]*d|ucrtbased|concrt[0-9]*d)\.dll' || true)
        [[ -z "$dbg" ]] && ok "$(basename "$pe"): no debug runtime imports" || bad "$(basename "$pe") links a debug runtime: $dbg"
      done < <(find "$tmp" -type f \( -iname '*.exe' -o -iname '*.dll' \))
      grep -q 'KUMKAJ_ENV=production' "$tmp/install-manifest.env" 2>/dev/null && ok "production build (install-manifest.env)" || echo "NOTE  no production marker in install-manifest.env"

      # Optional (informational in WACK): archives holding executables,
      # unsigned PE files, launches of other executables.
      arch_hits=""
      while IFS= read -r z; do
        if unzip -l "$z" 2>/dev/null | grep -qiE '\.(exe|dll)$'; then arch_hits+=" ${z#"$tmp"/}"; fi
      done < <(find "$tmp" -type f \( -iname '*.zip' -o -iname '*.cab' -o -iname '*.7z' \))
      [[ -z "$arch_hits" ]] && ok "no archives holding executables (archive files usage)" || echo "NOTE  archives with executables:$arch_hits"
      echo "NOTE  PE files are unsigned until Partner Center signs the package (optional Digitally signed file test warns on a local run)"
      launch=$(strings -a "$tmp/$exe_in" 2>/dev/null | grep -oE '^(CreateProcessW|CreateProcessA|ShellExecuteW|ShellExecuteExW|WinExec)$' | sort -u | tr '\n' ' ')
      [[ -n "$launch" ]] && echo "NOTE  optional Blocked executables test will list: $launch(allowed for runFullTrust)"
    fi
  fi
fi

echo
if (( fails )); then echo "WACK pre-check: $fails FAIL"; exit 1; fi
echo "WACK pre-check: all PASS (now run scripts/windows/run-wack.ps1 on Windows)"
