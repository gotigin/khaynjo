<#
.SYNOPSIS
  One-click WACK run inside a Windows VM, with everything written back to
  the folder this script sits in (a host shared folder).

.DESCRIPTION
  Put this script, run-wack.ps1 and the .msix in one folder the VM can see
  (e.g. the virtiofs share), then in Windows right-click this script >
  "Run with PowerShell" (it asks for admin itself). It:
    1. records the machine (Windows build, network) in wack-in-vm.log,
    2. installs the Windows SDK's App Certification Kit and Signing Tools
       if appcert.exe is missing (winsdksetup.exe from this folder; it
       fetches the parts, so the VM must be online),
    3. runs run-wack.ps1 on the newest .msix here,
    4. copies the WACK report XML next to this script and removes the
       throw-away test certificate again.
  Docs: docs/DEV.md Windows App Certification Kit.
#>
[CmdletBinding()]
param([string]$Package)
$ErrorActionPreference = 'Stop'
$Here = Split-Path -Parent $MyInvocation.MyCommand.Path

$admin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole(
  [Security.Principal.WindowsBuiltInRole]::Administrator)
if (-not $admin) {
  $argList = @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "`"$($MyInvocation.MyCommand.Path)`"")
  if ($Package) { $argList += @('-Package', "`"$Package`"") }
  Start-Process powershell -Verb RunAs -ArgumentList $argList
  return
}

# A click in the window puts the console in "Select" (QuickEdit) mode, which
# freezes the run until Esc. Turn QuickEdit off for this window.
try {
  Add-Type -Namespace KumkajWack -Name Console -MemberDefinition @'
[DllImport("kernel32.dll")] public static extern System.IntPtr GetStdHandle(int h);
[DllImport("kernel32.dll")] public static extern bool GetConsoleMode(System.IntPtr h, out uint m);
[DllImport("kernel32.dll")] public static extern bool SetConsoleMode(System.IntPtr h, uint m);
'@
  $hIn = [KumkajWack.Console]::GetStdHandle(-10)
  $mode = 0
  if ([KumkajWack.Console]::GetConsoleMode($hIn, [ref]$mode)) {
    [void][KumkajWack.Console]::SetConsoleMode($hIn, ($mode -band (-bnot 0x40)) -bor 0x80)
  }
} catch { Write-Host "QuickEdit left as is: $_" }

$log = Join-Path $Here 'wack-in-vm.log'
Start-Transcript -Path $log -Force | Out-Null
try {
  $os = Get-CimInstance Win32_OperatingSystem
  Write-Host "Computer: $env:COMPUTERNAME  Windows: $($os.Caption) $($os.Version) build $($os.BuildNumber)"
  Get-NetIPAddress -AddressFamily IPv4 -ErrorAction SilentlyContinue |
    Where-Object { $_.IPAddress -notlike '127.*' } |
    ForEach-Object { Write-Host "IPv4: $($_.InterfaceAlias) $($_.IPAddress)" }
  $online = Test-NetConnection -ComputerName 'go.microsoft.com' -Port 443 -InformationLevel Quiet -WarningAction SilentlyContinue
  Write-Host "Online (go.microsoft.com:443): $online"

  $kit = @("${env:ProgramFiles(x86)}\Windows Kits\10\App Certification Kit\appcert.exe",
           "$env:ProgramFiles\Windows Kits\10\App Certification Kit\appcert.exe") |
    Where-Object { Test-Path $_ } | Select-Object -First 1
  if ($kit) {
    Write-Host "App Certification Kit already installed: $kit ($((Get-Item $kit).VersionInfo.FileVersion))"
  } else {
    $setup = Join-Path $Here 'winsdksetup.exe'
    if (-not (Test-Path $setup)) {
      throw 'appcert.exe is missing: put winsdksetup.exe (Windows SDK installer from https://developer.microsoft.com/windows/downloads/windows-sdk/) in this folder. The VM must be online for it to fetch the parts.'
    }
    Write-Host "Installing App Certification Kit + Signing Tools with $setup"
    $p = Start-Process $setup -Wait -PassThru -ArgumentList @(
      '/features', 'OptionId.WindowsSoftwareLogoToolkit', 'OptionId.SigningTools',
      '/quiet', '/norestart', '/ceip', 'off', '/log', (Join-Path $Here 'winsdksetup.log'))
    Write-Host "winsdksetup exit code: $($p.ExitCode)"
  }

  if (-not $Package) {
    $Package = Get-ChildItem -Path $Here -Filter '*.msix' | Sort-Object LastWriteTime -Descending |
      Select-Object -First 1 -ExpandProperty FullName
  }
  if (-not $Package) { throw "No .msix in $Here" }
  Write-Host "Package: $Package  SHA256: $((Get-FileHash $Package).Hash)"

  # WACK must not read the package over the share while it installs it.
  $work = Join-Path $env:USERPROFILE 'Documents\kumkaj-wack'
  New-Item -ItemType Directory -Force -Path $work | Out-Null
  $local = Join-Path $work (Split-Path -Leaf $Package)
  Copy-Item $Package $local -Force

  $code = 0
  try {
    & (Join-Path $Here 'run-wack.ps1') -Package $local -ReportDir $work
    $code = $LASTEXITCODE
  } catch { Write-Host "run-wack.ps1 failed: $_"; $code = 2 }
  Get-ChildItem $work -Filter '*.xml' | Sort-Object LastWriteTime -Descending | Select-Object -First 1 |
    ForEach-Object { Copy-Item $_.FullName $Here -Force; Write-Host "Report copied: $($_.Name)" }
  & (Join-Path $Here 'run-wack.ps1') -Cleanup
  Write-Host "DONE exit=$code"
} finally {
  Stop-Transcript | Out-Null
}
