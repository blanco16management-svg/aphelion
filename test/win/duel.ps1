# An older build against this one on the same computer, taking turns, each time with nothing left behind by the one before.
param([string]$Old, [string]$New, [int]$Rounds = 3, [string]$Name = 'perf')
$ErrorActionPreference = 'Continue'
$here = $PSScriptRoot; $out = Join-Path (Get-Location) 'shots'; New-Item -ItemType Directory -Force $out | Out-Null
try { Set-DisplayResolution -Width 1920 -Height 1080 -Force | Out-Null } catch { "screen: $_" }
Start-Process python -ArgumentList "`"$here\..\server.py`"" -WindowStyle Hidden
(New-Object -ComObject Shell.Application).MinimizeAll()
Start-Sleep 2
$env:APHELION_DRIVE = Join-Path $here "$Name.txt"
$bad = 0
foreach ($r in 0..$Rounds) {
  foreach ($who in 'old', 'new') {
    $env:APHELION_DATA = Join-Path $env:RUNNER_TEMP "duel-$who-$r"
    $log = "$out\duel-$who-$r.log"
    $p = Start-Process $(if ($who -eq 'old') { $Old } else { $New }) -WorkingDirectory $out -RedirectStandardOutput $log -RedirectStandardError "$log.err" -PassThru
    $null = $p.Handle
    if (-not $p.WaitForExit(120000)) { $p.Kill(); "STUCK" | Add-Content $log; $bad++ }
    # The very first one also pays for a computer that has never opened a page. It is shown, and not counted.
    "=== duel $r $who"; Get-Content $log
    Start-Sleep 3
  }
}
exit $bad
