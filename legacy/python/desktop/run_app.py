"""SkillManage desktop entrypoint (native Qt GUI).

Used for local development and as the PyInstaller target.
"""

from __future__ import annotations

import argparse
import os
import sys
from pathlib import Path


def _bundle_dirs() -> list[Path]:
    """Return candidate directories to add to sys.path.

    Works for both source layout and PyInstaller frozen layout.
    """
    dirs: list[Path] = []
    # When frozen by PyInstaller, __file__ is the extracted script inside a temp dir.
    # Use the executable directory as the canonical location for sibling modules.
    if getattr(sys, "frozen", False):
        exe_dir = Path(sys.executable).resolve().parent
        dirs.append(exe_dir)
        # PyInstaller onefile sets _MEIPASS; onedir puts sibling .py next to exe
        meipass = getattr(sys, "_MEIPASS", None)
        if meipass:
            dirs.append(Path(meipass))
        else:
            internal = exe_dir / "_internal"
            if internal.is_dir():
                dirs.append(internal)
    # Source layout: desktop/ folder
    here = Path(__file__).resolve().parent
    dirs.append(here)
    # repo backend/ for `import app`
    backend = here.parent / "backend"
    if backend.is_dir():
        dirs.append(backend)
    return dirs


def _bootstrap_path() -> None:
    for d in _bundle_dirs():
        s = str(d)
        if s not in sys.path:
            sys.path.insert(0, s)


def main(argv: list[str] | None = None) -> int:
    _bootstrap_path()
    parser = argparse.ArgumentParser(description="SkillManage desktop app")
    parser.add_argument(
        "--server",
        action="store_true",
        help="Optional: also start the HTTP API server in the background (for debug)",
    )
    parser.add_argument("--host", default=os.getenv("SKILLMANAGE_HOST", "127.0.0.1"))
    parser.add_argument("--port", type=int, default=int(os.getenv("SKILLMANAGE_PORT", "8765")))
    args, qt_args = parser.parse_known_args(argv)

    from app.runtime_paths import apply_runtime_env

    apply_runtime_env()

    if args.server:
        import threading

        import uvicorn

        def _serve() -> None:
            uvicorn.run("app.main:app", host=args.host, port=args.port, log_level="warning", access_log=False)

        threading.Thread(target=_serve, daemon=True).start()

    # Ensure Qt gets a clean argv (strip our flags)
    qt_argv = [sys.argv[0], *qt_args]
    # Desktop GUI lives inside the app package so PyInstaller always bundles it
    from app.desktop_gui import run_gui

    return run_gui(qt_argv)


if __name__ == "__main__":
    raise SystemExit(main())
