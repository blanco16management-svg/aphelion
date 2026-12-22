# Runs the test scripts named on the command line with the test build and keeps what they print and photograph.
param([string]$Exe, [string]$Names)
$ErrorActionPreference = 'Continue'
$here = $PSScriptRoot; $out = Join-Path (Get-Location) 'shots'; New-Item -ItemType Directory -Force $out | Out-Null
try { Set-DisplayResolution -Width 1920 -Height 1080 -Force | Out-Null } catch { "screen: $_" }
Start-Process python -ArgumentList "`"$here\..\server.py`"" -WindowStyle Hidden
(New-Object -ComObject Shell.Application).MinimizeAll()
Start-Sleep 2
$bad = 0
foreach ($n in $Names -split ' ') {
  if ($n -eq 'big') { & "$here\scale.ps1" 2; Start-Sleep 2 }
  # "again-x" opens what "x" left behind.
  if ($n -match '^stress(\d+)$') { python "$here\..\stress.py" $Matches[1] | Set-Content -Encoding ascii "$here\$n.txt" }
  $env:HUSH_DATA = Join-Path $env:RUNNER_TEMP "data-$($n -replace '^again-')"; $env:HUSH_DRIVE = Join-Path $here "$n.txt"
  $p = Start-Process $Exe -WorkingDirectory $out -RedirectStandardOutput "$out\$n.log" -RedirectStandardError "$out\$n.err" -PassThru
  $null = $p.Handle
  if (-not $p.WaitForExit(90000)) { $p.Kill(); "STUCK" | Add-Content "$out\$n.log" }
  "exit $($p.ExitCode)" | Add-Content "$out\$n.log"
  if ($p.ExitCode -ne 0) { $bad++ }
  "=== $n"; Get-Content "$out\$n.log"; Get-Content "$out\$n.err"
}
exit $bad
