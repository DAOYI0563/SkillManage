# Build SkillManage Windows native desktop package (PySide6 + PyInstaller)
#
# Prerequisites (Windows):
#   - uv  (https://docs.astral.sh/uv/)
#   - Optional: Inno Setup 6 for Setup.exe
#
# Usage:
#   .\scripts\build-windows.ps1
#   .\scripts\build-windows.ps1 -SkipInstaller

param(
    [switch]$SkipInstaller,
    [string]$PythonVersion = "3.12"
)

$ErrorActionPreference = "Stop"
$Root = Resolve-Path (Join-Path $PSScriptRoot "..")
Set-Location $Root

function Write-Step($msg) {
    Write-Host ""
    Write-Host "==> $msg" -ForegroundColor Cyan
}

Write-Step "Repo: $Root"

if (-not (Get-Command uv -ErrorAction SilentlyContinue)) {
    throw "uv not found. Install from https://docs.astral.sh/uv/"
}

$env:UV_PROJECT_ENVIRONMENT = Join-Path $Root "backend\.venv-win"
$env:UV_LINK_MODE = "copy"
Write-Host "UV_PROJECT_ENVIRONMENT=$env:UV_PROJECT_ENVIRONMENT"

Write-Step "Sync backend deps (PySide6 + PyInstaller), Python $PythonVersion"
Push-Location (Join-Path $Root "backend")
uv sync --python $PythonVersion
if ($LASTEXITCODE -ne 0) { throw "uv sync failed" }
uv add --dev pyinstaller --python $PythonVersion
if ($LASTEXITCODE -ne 0) { throw "uv add pyinstaller failed" }
Pop-Location

Write-Step "Clean previous dist/build"
$distDir = Join-Path $Root "dist"
$buildDir = Join-Path $Root "build"
if (Test-Path $distDir) { Remove-Item -Recurse -Force $distDir }
if (Test-Path $buildDir) { Remove-Item -Recurse -Force $buildDir }

Write-Step "PyInstaller onedir (native GUI)"
Push-Location $Root
uv --directory backend run pyinstaller (Join-Path $Root "desktop\skillmanage.spec") --noconfirm --clean --distpath (Join-Path $Root "dist") --workpath (Join-Path $Root "build")
if ($LASTEXITCODE -ne 0) { throw "pyinstaller failed with exit $LASTEXITCODE" }
Pop-Location

$exe = Join-Path $Root "dist\SkillManage\SkillManage.exe"
if (-not (Test-Path $exe)) {
    throw "Build failed: $exe not found"
}
Write-Host "Built: $exe" -ForegroundColor Green

Write-Step "Create portable zip"
$zip = Join-Path $Root "dist\SkillManage-portable.zip"
if (Test-Path $zip) { Remove-Item -Force $zip }
Compress-Archive -Path (Join-Path $Root "dist\SkillManage\*") -DestinationPath $zip
Write-Host "Portable: $zip" -ForegroundColor Green

if (-not $SkipInstaller) {
    Write-Step "Look for Inno Setup (ISCC)"
    $isccCandidates = @(
        "${env:LocalAppData}\Programs\Inno Setup 6\ISCC.exe",
        "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe",
        "${env:ProgramFiles}\Inno Setup 6\ISCC.exe"
    )
    $iscc = $isccCandidates | Where-Object { Test-Path $_ } | Select-Object -First 1
    if ($iscc) {
        Write-Host "Using $iscc"
        & $iscc (Join-Path $Root "desktop\installer.iss")
        if ($LASTEXITCODE -ne 0) { throw "ISCC failed" }
        $setup = Get-ChildItem (Join-Path $Root "dist\installer\SkillManage-Setup-*.exe") -ErrorAction SilentlyContinue | Select-Object -First 1
        if ($setup) {
            Write-Host "Installer: $($setup.FullName)" -ForegroundColor Green
        }
    } else {
        Write-Host "Inno Setup not found — skipped Setup.exe." -ForegroundColor Yellow
    }
}

Write-Step "Done"
Write-Host @"

Outputs:
  Portable folder : dist\SkillManage\SkillManage.exe
  Portable zip    : dist\SkillManage-portable.zip
  Setup installer : dist\installer\SkillManage-Setup-0.1.0.exe  (if Inno Setup installed)

Native Qt window — no browser required.
Data/config:
  %LOCALAPPDATA%\SkillManage\
"@
