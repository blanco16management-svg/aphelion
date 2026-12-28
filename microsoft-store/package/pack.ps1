# Makes the package for the Microsoft Store from the finished program. GitHub runs it: see .github/workflows/store.yml.
#   pack.ps1 -Exe target\release\aphelion.exe -Out dist
# The three words from Partner Center come from the form in GitHub, or else from identity.txt. Without them the package is only for trying.
param([string]$Exe, [string]$Out)
$ErrorActionPreference = 'Stop'
$here = $PSScriptRoot; $root = Resolve-Path "$here\..\.."
$saved = @{}; Get-Content "$here\identity.txt" | ForEach-Object { $k, $v = $_ -split '=', 2; if ($v) { $saved[$k.Trim()] = $v.Trim() } }
function Word($form, $key) { if ("$form".Trim()) { "$form".Trim() } else { $saved[$key] } }
$name = Word $env:STORE_NAME 'Name'; $publisher = Word $env:STORE_PUBLISHER 'Publisher'; $shown = Word $env:STORE_PUBLISHER_NAME 'Publisher display name'
$app = Word $env:STORE_APP_NAME 'Product name'; if (-not $app) { $app = 'Aphelion' }
$real = [bool]($name -and $publisher -and $shown)
if (-not $real) {
  if ($name -or $publisher -or $shown) { throw 'Fill in all three: Name, Publisher and Publisher display name.' }
  $name = 'Aphelion.Try'; $publisher = 'CN=Aphelion Try'; $shown = 'Aphelion (only for trying)'
}
if ($name -notmatch '^[A-Za-z0-9.-]{3,50}$') { throw "This is not a package name: $name. Copy the one called Package/Identity/Name." }
if ($publisher -notmatch '^CN=.+') { throw "The publisher has to start with CN=. Copy the one called Package/Identity/Publisher." }
$version = [regex]::Match((Get-Content "$root\Cargo.toml" -Raw), '(?m)^version = "(\d+\.\d+\.\d+)"').Groups[1].Value + '.0'

$tools = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\10.*\x64\makeappx.exe" | Sort-Object { [version]$_.Directory.Parent.Name } | Select-Object -Last 1
if (-not $tools) { throw 'The Windows SDK is missing.' }
$tools = $tools.DirectoryName
$box = Join-Path ([IO.Path]::GetTempPath()) "aphelion-package-$PID"; New-Item -ItemType Directory $box | Out-Null
Copy-Item $Exe "$box\Aphelion.exe"; Copy-Item "$root\LICENSE" $box; Copy-Item "$here\logos" $box -Recurse
$text = Get-Content "$here\AppxManifest.xml" -Raw
foreach ($p in @(@('@NAME@', $name), @('@PUBLISHER@', $publisher), @('@PUBLISHERNAME@', $shown), @('@VERSION@', $version), @('@APPNAME@', $app))) { $text = $text.Replace($p[0], [Security.SecurityElement]::Escape($p[1])) }
[IO.File]::WriteAllText("$box\AppxManifest.xml", $text)
# The list that tells Windows which logo is for which size.
$list = "$box.xml"
& "$tools\makepri.exe" createconfig /cf $list /dq en-US /o | Out-Null; if ($LASTEXITCODE) { throw 'makepri createconfig' }
# One file for all sizes, instead of one for each scale of the screen.
$x = [xml](Get-Content $list -Raw); $x.SelectNodes('//packaging') | ForEach-Object { $null = $_.ParentNode.RemoveChild($_) }; $x.Save($list)
& "$tools\makepri.exe" new /pr $box /cf $list /mn "$box\AppxManifest.xml" /of "$box\resources.pri" /o | Out-Null; if ($LASTEXITCODE) { throw 'makepri new' }
New-Item -ItemType Directory -Force $Out | Out-Null
$file = Join-Path $Out $(if ($real) { "Aphelion-$version-for-the-Store.msix" } else { "Aphelion-$version-only-for-trying.msix" })
& "$tools\makeappx.exe" pack /d $box /p $file /h SHA256 /o; if ($LASTEXITCODE) { throw 'makeappx pack' }
Remove-Item $box -Recurse; Remove-Item $list
"file=$file"; "publisher=$publisher"; "name=$name"
if ($env:GITHUB_OUTPUT) { "file=$file", "publisher=$publisher", "name=$name", "tools=$tools" | Add-Content $env:GITHUB_OUTPUT }
