# -*- mode: python ; coding: utf-8 -*-
"""PyInstaller spec for SkillManage native desktop (Windows onedir)."""

from pathlib import Path

from PyInstaller.utils.hooks import collect_all, collect_submodules

block_cipher = None
SPECDIR = Path(SPECPATH).resolve()
ROOT = SPECDIR.parent

datas = [
    (str(ROOT / ".env.example"), "."),
    (str(ROOT / "desktop" / "icon.ico"), "."),
]

binaries = []
hiddenimports = [
    "app",
    "app.main",
    "app.db",
    "app.llm",
    "app.models",
    "app.paths",
    "app.scanner",
    "app.runtime_paths",
    "app.services",
    "gui_app",
    "PySide6",
    "shiboken6",
    "yaml",
    "httpx",
    "dotenv",
    "anyio",
    "pydantic",
]

for pkg in ("PySide6", "shiboken6", "httpx", "pydantic", "pydantic_core", "anyio"):
    try:
        pkg_datas, pkg_binaries, pkg_hidden = collect_all(pkg)
        datas += pkg_datas
        binaries += pkg_binaries
        hiddenimports += pkg_hidden
    except Exception:
        try:
            hiddenimports += collect_submodules(pkg)
        except Exception:
            pass

a = Analysis(
    [str(ROOT / "desktop" / "run_app.py")],
    pathex=[str(ROOT / "backend"), str(ROOT / "desktop")],
    binaries=binaries,
    datas=datas,
    hiddenimports=sorted(set(hiddenimports)),
    hookspath=[],
    hooksconfig={},
    runtime_hooks=[],
    excludes=[
        "tkinter",
        "matplotlib",
        "numpy",
        "scipy",
        "pandas",
        "IPython",
        "pytest",
    ],
    win_no_prefer_redirects=False,
    win_private_assemblies=False,
    cipher=block_cipher,
    noarchive=False,
)

pyz = PYZ(a.pure, a.zipped_data, cipher=block_cipher)

exe = EXE(
    pyz,
    a.scripts,
    [],
    exclude_binaries=True,
    name="SkillManage",
    debug=False,
    bootloader_ignore_signals=False,
    strip=False,
    upx=False,
    console=False,  # pure GUI, no console window
    disable_windowed_traceback=False,
    argv_emulation=False,
    target_arch=None,
    codesign_identity=None,
    entitlements_file=None,
    icon=str(ROOT / "desktop" / "icon.ico") if (ROOT / "desktop" / "icon.ico").is_file() else None,
)

coll = COLLECT(
    exe,
    a.binaries,
    a.zipfiles,
    a.datas,
    strip=False,
    upx=False,
    upx_exclude=[],
    name="SkillManage",
)
