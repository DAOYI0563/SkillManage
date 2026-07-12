$ErrorActionPreference = "Stop"
$legacyRoot = Resolve-Path (Join-Path $PSScriptRoot "..")
$exe = Join-Path $legacyRoot "dist\SkillManage\SkillManage.exe"
Remove-Item "$env:LOCALAPPDATA\SkillManage\skillmanage.log" -ErrorAction SilentlyContinue
Set-Location "$env:USERPROFILE\Desktop"
$proc = Start-Process -FilePath $exe -PassThru -WindowStyle Normal
Write-Output "launched pid=$($proc.Id)"
Start-Sleep -Seconds 6
$p = Get-Process | Where-Object { $_.Id -eq $proc.Id }
if ($p) {
    Write-Output "alive=1 title=$($p.MainWindowTitle) handles=$($p.HandleCount)"
} else {
    Write-Output "alive=0 exit=$($proc.ExitCode)"
}
Get-Process | Where-Object { $_.Id -eq $proc.Id } | Stop-Process -Force -ErrorAction SilentlyContinue
Write-Output "--- log ---"
Get-Content "$env:LOCALAPPDATA\SkillManage\skillmanage.log" -ErrorAction SilentlyContinue | Select-Object -Last 10
Write-Output "=== END ==="
