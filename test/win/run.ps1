# Runs the test scripts named on the command line with the test build and keeps what they print and photograph.
param([string]$Exe, [string]$Names)
$ErrorActionPreference = 'Continue'
$here = $PSScriptRoot; $out = Join-Path (Get-Location) 'shots'; New-Item -ItemType Directory -Force $out | Out-Null
try { Set-DisplayResolution -Width 1920 -Height 1080 -Force | Out-Null } catch { "screen: $_" }
# A pretend new version: a small program that only writes down how it was started.
$up = Join-Path $env:RUNNER_TEMP 'up'; New-Item -ItemType Directory -Force $up | Out-Null; $env:APHELION_UP = $up; $ran = Join-Path $env:TEMP 'aphelion-was-updated.txt'
if ($Names -match 'update') {
  $code = 'public class P { public static void Main(string[] a) { System.IO.File.WriteAllText(System.IO.Path.Combine(System.IO.Path.GetTempPath(), "aphelion-was-updated.txt"), string.Join(" ", a)); } }'
  powershell -NoProfile -Command "Add-Type -TypeDefinition '$code' -OutputType ConsoleApplication -OutputAssembly '$up\Aphelion-Setup.exe'"
  $sum = (Get-FileHash "$up\Aphelion-Setup.exe" -Algorithm SHA256).Hash.ToLower()
  # update-beta: nothing new in Stable, and one in Beta. update-forged: somebody got into the website, but doesn't have the key.
  foreach ($v in @(@('update', $sum, '9.1.0'), @('update-bad', ('0' * 64), '9.1.0'), @('update-beta', $sum, '0.1.0'), @('update-beta-beta', $sum, '9.2.0-beta.1'), @('update-chat', $sum, '0.1.0'), @('update-chat-beta', $sum, '9.2.0-beta.1'), @('update-forged', $sum, '9.1.0'))) {
    $sign = node "$here\..\..\sign.mjs" test $(if ($v[0] -eq 'update-forged') { '9.0.0' } else { $v[2] }) Aphelion-Setup.exe $v[1]
    @{ tag_name = "v$($v[2])"; assets = @(@{ name = 'Aphelion-Setup.exe'; browser_download_url = 'http://127.0.0.1:8931/up/Aphelion-Setup.exe'; digest = "sha256:$($v[1])"; signature = "$sign" }) } | ConvertTo-Json -Depth 5 | Set-Content -Encoding ascii "$up\$($v[0]).json"
  }
}
# GitHub's computers are in Greenwich and like it light, which is just what a Tor page has to say. There nobody would see that it says what is true.
if ($Names -match 'cloak') { tzutil /s 'W. Europe Standard Time'; Set-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize' AppsUseLightTheme 0 }
# Everybody's Windows moves things. A server's doesn't, unless it is told to.
Add-Type -Namespace W -Name U -MemberDefinition '[DllImport("user32.dll")] public static extern bool SystemParametersInfo(uint a, uint b, System.IntPtr c, uint d);'
Start-Process python -ArgumentList "`"$here\..\server.py`"" -WindowStyle Hidden
# Aphelion's own server, with a database in memory and pretend weather.
if ($Names -match 'you|place') { Start-Process node -ArgumentList "`"$here\..\..\server\test.mjs`" serve 8933" -WindowStyle Hidden; $env:APHELION_SERVER = 'http://127.0.0.1:8933' }
# The other side of the chat: a server and an owner who answers. It says the key that chats are locked for.
if ($Names -match 'chat') {
  Start-Process node -ArgumentList "`"$here\..\chat.mjs`" 8936" -WindowStyle Hidden -RedirectStandardOutput "$out\owner.txt"
  $env:APHELION_CHAT = 'http://127.0.0.1:8936'; for ($i = 0; $i -lt 40 -and -not $env:APHELION_OWNER; $i++) { Start-Sleep -Milliseconds 250; $env:APHELION_OWNER = Get-Content "$out\owner.txt" -TotalCount 1 -ErrorAction SilentlyContinue }
}
(New-Object -ComObject Shell.Application).MinimizeAll()
# It makes itself a certificate first, and that takes a slow computer a while.
for ($i = 0; $i -lt 80; $i++) { try { Invoke-WebRequest http://127.0.0.1:8931/white -UseBasicParsing -TimeoutSec 3 | Out-Null; break } catch { Start-Sleep -Milliseconds 500 } }
"=== the test server answers after $([int]($i / 2)) s"
Start-Sleep 2
# The first start of the engine on a new computer took up to 20 seconds. That isn't what the tests are about, so it is started once before them.
$env:APHELION_DATA = Join-Path $env:RUNNER_TEMP 'data-warm'; $env:APHELION_DRIVE = Join-Path $env:RUNNER_TEMP 'warm.txt'; Set-Content -Encoding ascii $env:APHELION_DRIVE "wait 70`nquit"
$p = Start-Process $Exe -WorkingDirectory $env:RUNNER_TEMP -RedirectStandardOutput "$env:RUNNER_TEMP\warm.log" -RedirectStandardError "$env:RUNNER_TEMP\warm.err" -PassThru
for ($i = 0; $i -lt 120 -and -not (Select-String -Quiet -Pattern 'first page after' "$env:RUNNER_TEMP\warm.log"); $i++) { Start-Sleep -Milliseconds 500 }
"=== first start: $(Select-String -Pattern 'first page after' "$env:RUNNER_TEMP\warm.log" | ForEach-Object Line)"
$p.Kill(); Start-Sleep 2
$bad = 0
foreach ($n in $Names -split ' ') {
  if ($n -eq 'big') { & "$here\scale.ps1" 2; Start-Sleep 2 }
  # SPI_SETCLIENTAREAANIMATION
  [W.U]::SystemParametersInfo(0x1043, 0, [IntPtr][int]($n -ne 'still'), 0) | Out-Null
  # "again-x" opens what "x" left behind.
  if ($n -match '^stress(\d+)$') { python "$here\..\stress.py" $Matches[1] | Set-Content -Encoding ascii "$here\$n.txt" }
  $env:APHELION_DATA = Join-Path $env:RUNNER_TEMP "data-$($n -replace '^again-')"; $env:APHELION_DRIVE = Join-Path $here "$n.txt"
  # The pretend extension comes from the test server instead of the Chrome Web Store.
  $env:APHELION_STORE = if ($n -match '^ext') { 'http://127.0.0.1:8931/' } else { $null }
  if ($n -match '^ext') { $env:APHELION_DRIVE = Join-Path $env:RUNNER_TEMP "$n.txt"; (Get-Content "$here\$n.txt" -Raw).Replace('%ID%', (Get-Content "$here\..\ext\hello.id" -Raw).Trim()) | Set-Content -Encoding ascii $env:APHELION_DRIVE }
  # These are drawn with the graphics chip, which the test computer doesn't have: there the processor does it.
  $drawn = $n -in 'journey', 'two-soft'
  $env:APHELION_CHIP = if ($drawn) { 'soft' } else { $null }; $env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = if ($drawn) { '--enable-unsafe-swiftshader' } else { $null }
  # Pulls the plug, and puts it back in after a while.
  $env:APHELION_UNPLUGGED = if ($n -eq 'offline') { Join-Path $env:RUNNER_TEMP 'unplugged' } else { $null }
  if ($n -eq 'offline') { Set-Content $env:APHELION_UNPLUGGED 'x'; Start-Process powershell -ArgumentList "-NoProfile -Command Start-Sleep 46; Remove-Item '$env:APHELION_UNPLUGGED'" -WindowStyle Hidden }
  # The same, without the empty page the engine itself keeps ready.
  $env:APHELION_ARGS = if ($n -eq 'memory-lean') { ',SpareRendererForSitePerProcess' } else { $null }
  # What is new, as after an update.
  # Another day: the first of January in the morning, and the last minute before it.
  $day = if ($n -match 'newyear$') { '2027-01-01T10:00:00' } elseif ($n -eq 'midnight') { '2026-12-31T23:59:30' } elseif ((Get-Date).DayOfYear -le 7) { "$((Get-Date).Year)-01-08T10:00:00" } else { $null }
  $env:APHELION_TODAY = if ($day) { ([DateTimeOffset][DateTime]::Parse($day)).ToUnixTimeSeconds() } else { $null }
  $env:APHELION_NEWS = if ($n -eq 'again-tour') { '1' } else { $null }
  # Everything a Tor window does, without Tor: every site is the test server.
  $env:APHELION_PRETOR = if ($n -match '^cloak') { '1' } else { $null }
  # Downloaded again: nothing is left but the key in the vault, from the one before.
  $env:APHELION_FIND = if ($n -eq 'you-back') { '1' } else { $null }
  # The leaderboard reads the key by itself. It gets a vault of its own, so it doesn't find the name of the one before.
  $env:APHELION_VAULT = if ($n -eq 'you-fall') { Join-Path $env:TEMP "aphelion-$n.vault" } else { $null }
  # Only the song may be heard, by Aphelion itself.
  $env:APHELION_SOUND = if ($n -in 'beat', 'feel') { '1' } else { $null }
  $env:APHELION_UPDATE = if ($n -match '^update') { "http://127.0.0.1:8931/up/$n.json" } else { $null }; Remove-Item $ran -ErrorAction SilentlyContinue
  # A pretend app for links that start with aphtest: it writes down every link it gets.
  $links = Join-Path $env:TEMP 'aphelion-links.txt'; Remove-Item $links -ErrorAction SilentlyContinue
  if ($n -eq 'signin') {
    $k = 'HKCU:\Software\Classes\aphtest'; New-Item -Force "$k\shell\open\command" | Out-Null; New-ItemProperty -Force $k 'URL Protocol' -Value '' | Out-Null
    Set-Item "$k\shell\open\command" "powershell.exe -NoProfile -WindowStyle Hidden -ExecutionPolicy Bypass -File `"$here\link.ps1`" `"%1`""
  }
  $p = Start-Process $Exe -WorkingDirectory $out -RedirectStandardOutput "$out\$n.log" -RedirectStandardError "$out\$n.err" -PassThru
  $null = $p.Handle
  if (-not $p.WaitForExit(130000)) {
    # Where every thread of it stands, for as long as it can still be asked.
    $cdb = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\*\Debuggers\x64\cdb.exe" -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($cdb) { & $cdb.FullName -p $p.Id -y (Split-Path $Exe) -c '~0kc 70; .echo ----; ~*kc 14; qd' 2>&1 | Out-File "$out\$n.where"; Get-Content "$out\$n.where" | Select-Object -First 260 | Add-Content "$out\$n.log" } else { "no debugger here" | Add-Content "$out\$n.log" }
    $p.Kill(); "STUCK" | Add-Content "$out\$n.log"
  }
  "exit $($p.ExitCode)" | Add-Content "$out\$n.log"
  if ($n -match '^update') {
    Start-Sleep 2; $got = if (Test-Path $ran) { Get-Content $ran } else { 'nothing' }
    "installer ran with: $got" | Add-Content "$out\$n.log"
    if (($n -in 'update', 'update-beta') -ne ($got -match '/UPDATE=1 /RELAUNCH=1')) { "WRONG" | Add-Content "$out\$n.log"; $bad++ }
  }
  if ($p.ExitCode -ne 0) { Get-Content (Join-Path $env:APHELION_DATA 'stopped') -ErrorAction SilentlyContinue | ForEach-Object { "stopped at: $_" } | Add-Content "$out\$n.log" }
  # These two have to stop by themselves.
  if (($p.ExitCode -ne 0) -ne ($n -in 'panic', 'fault')) { $bad++ }
  if ($n -eq 'signin') { Start-Sleep 3; Get-Content $links -ErrorAction SilentlyContinue | ForEach-Object { "app got $_" } | Add-Content "$out\$n.log" }
  if (Test-Path "$here\$n.want") {
    # In this order: every line of the list has to be in there, after the one before it.
    $log = @(Get-Content "$out\$n.log"); $at = 0
    foreach ($w in Get-Content "$here\$n.want") { while ($at -lt $log.Count -and -not $log[$at].Contains($w)) { $at++ }; if ($at -ge $log.Count) { "WRONG, missing: $w" | Add-Content "$out\$n.log"; $bad++; break }; $at++ }
  }
  # What a page of these says is wrong counts as well, not only a crash.
  if (($drawn -or $n -in 'crowd', 'place', 'you', 'two', 'chat', 'offline') -and (Select-String -Quiet -Pattern 'WRONG|js error' "$out\$n.log")) { $bad++ }
  # One of Aphelion's own pages that stops halfway is always wrong.
  if (Select-String -Quiet -Pattern 'js error by itself' "$out\$n.log") { $bad++ }
  "=== $n"; Get-Content "$out\$n.log"; Get-Content "$out\$n.err"
}
# Some of the pictures, small, in the log itself: for whoever can read that and nothing else.
Add-Type -AssemblyName System.Drawing
foreach ($p in "$env:SHOW" -split ' ') {
  if (-not $p -or -not (Test-Path "$out\$p")) { continue }
  $a = [System.Drawing.Image]::FromFile("$out\$p"); $w = [Math]::Min(1100, $a.Width); $b = New-Object System.Drawing.Bitmap $a, $w, ([int]($a.Height * $w / $a.Width)); $m = New-Object System.IO.MemoryStream
  $b.Save($m, [System.Drawing.Imaging.ImageFormat]::Jpeg); "PICTURE $p $([Convert]::ToBase64String($m.ToArray()))"
}
exit $bad
