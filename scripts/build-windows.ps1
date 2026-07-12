$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root
cmd.exe /d /c scripts\check-rust-windows.cmd
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
cmd.exe /d /c scripts\build-tauri-windows.cmd
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
$out = Join-Path $root 'artifacts\SkillManage-0.2.1'
New-Item $out -ItemType Directory -Force | Out-Null
Copy-Item 'src-tauri\target\release\SkillManage.exe' $out -Force
Copy-Item 'src-tauri\target\release\bundle\nsis\SkillManage_0.2.1_x64-setup.exe' $out -Force
Copy-Item 'src-tauri\target\release\bundle\msi\SkillManage_0.2.1_x64_en-US.msi' $out -Force
Compress-Archive -Path (Join-Path $out 'SkillManage.exe') -DestinationPath (Join-Path $out 'SkillManage_0.2.1_x64-portable.zip') -Force
Get-ChildItem $out -File | Where-Object Name -ne 'SHA256SUMS.txt' | Get-FileHash -Algorithm SHA256 | ForEach-Object { "{0}  {1}" -f $_.Hash, (Split-Path $_.Path -Leaf) } | Set-Content (Join-Path $out 'SHA256SUMS.txt')
Write-Host "Build complete: $out"
