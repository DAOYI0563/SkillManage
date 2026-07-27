$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root
$tauriConfig = Get-Content (Join-Path $root 'src-tauri\tauri.conf.json') -Raw | ConvertFrom-Json
$version = [string]$tauriConfig.version
if ([string]::IsNullOrWhiteSpace($version)) { throw 'Tauri package version is missing.' }

cmd.exe /d /c scripts\check-rust-windows.cmd
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
cmd.exe /d /c scripts\build-tauri-windows.cmd
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

$releaseRoot = Join-Path $root 'src-tauri\target\release'
$out = Join-Path $root "artifacts\SkillManage-$version"
New-Item $out -ItemType Directory -Force | Out-Null
Copy-Item (Join-Path $releaseRoot 'SkillManage.exe') $out -Force
Copy-Item (Join-Path $releaseRoot "bundle\nsis\SkillManage_${version}_x64-setup.exe") $out -Force
Copy-Item (Join-Path $releaseRoot "bundle\msi\SkillManage_${version}_x64_en-US.msi") $out -Force
Compress-Archive -Path (Join-Path $out 'SkillManage.exe') -DestinationPath (Join-Path $out "SkillManage_${version}_x64-portable.zip") -Force
Get-ChildItem $out -File |
  Where-Object Name -ne 'SHA256SUMS.txt' |
  Sort-Object Name |
  Get-FileHash -Algorithm SHA256 |
  ForEach-Object { "{0}  {1}" -f $_.Hash, (Split-Path $_.Path -Leaf) } |
  Set-Content (Join-Path $out 'SHA256SUMS.txt') -Encoding ascii
Write-Host "Build complete: $out"
