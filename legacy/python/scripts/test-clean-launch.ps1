$ErrorActionPreference = "Stop"
$legacyRoot = Resolve-Path (Join-Path $PSScriptRoot "..")
$exe = Join-Path $legacyRoot "dist\SkillManage\SkillManage.exe"
Set-Location "$env:USERPROFILE\Desktop"
$proc = Start-Process -FilePath $exe -PassThru
Start-Sleep -Seconds 6
$p = Get-Process | Where-Object { $_.Id -eq $proc.Id }
if ($p) {
    $title = $p.MainWindowTitle
    Write-Output "alive=1 title=[$title] handles=$($p.HandleCount)"
} else {
    Write-Output "alive=0 exit=$($proc.ExitCode)"
}
Get-Process | Where-Object { $_.Id -eq $proc.Id } | Stop-Process -Force -ErrorAction SilentlyContinue
Write-Output "done"
