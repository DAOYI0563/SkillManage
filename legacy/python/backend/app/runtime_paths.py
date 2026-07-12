from __future__ import annotations

import os
import sys
from pathlib import Path


def is_frozen() -> bool:
    return bool(getattr(sys, "frozen", False))


def bundle_dir() -> Path:
    """Directory that contains packaged resources (read-only when frozen)."""
    if is_frozen():
        # PyInstaller onedir/onefile sets _MEIPASS for extracted/bundled data
        meipass = getattr(sys, "_MEIPASS", None)
        if meipass:
            return Path(meipass)
        return Path(sys.executable).resolve().parent
    # backend/app/runtime_paths.py -> repo root
    return Path(__file__).resolve().parents[2]


def install_dir() -> Path:
    """Directory next to the executable (writable only for portable mode)."""
    if is_frozen():
        return Path(sys.executable).resolve().parent
    return bundle_dir()


def user_data_dir() -> Path:
    """Writable application data directory."""
    if env := os.getenv("DATA_DIR"):
        return Path(env)
    if is_frozen() and os.name == "nt":
        base = Path(os.environ.get("LOCALAPPDATA") or (Path.home() / "AppData" / "Local"))
        return base / "SkillManage" / "data"
    if is_frozen():
        return Path.home() / ".local" / "share" / "skillmanage" / "data"
    return bundle_dir() / "data"


def user_config_dir() -> Path:
    if env := os.getenv("SKILLMANAGE_CONFIG_DIR"):
        return Path(env)
    if is_frozen() and os.name == "nt":
        base = Path(os.environ.get("LOCALAPPDATA") or (Path.home() / "AppData" / "Local"))
        return base / "SkillManage"
    if is_frozen():
        return Path.home() / ".config" / "skillmanage"
    return bundle_dir()


def frontend_dist_dir() -> Path | None:
    env = os.getenv("FRONTEND_DIST")
    candidates: list[Path] = []
    if env:
        candidates.append(Path(env))
    candidates.extend(
        [
            bundle_dir() / "frontend" / "dist",
            install_dir() / "frontend" / "dist",
            install_dir() / "dist",
            Path.cwd() / "frontend" / "dist",
        ]
    )
    for candidate in candidates:
        if (candidate / "index.html").is_file():
            return candidate
    return None


def default_env_path() -> Path:
    if env := os.getenv("LLM_ENV_PATH"):
        return Path(env)
    # Prefer user config when frozen so Program Files installs stay read-only
    if is_frozen():
        return user_config_dir() / ".env"
    root_env = bundle_dir() / ".env"
    return root_env


def ensure_user_dirs() -> None:
    user_data_dir().mkdir(parents=True, exist_ok=True)
    user_config_dir().mkdir(parents=True, exist_ok=True)
    env_path = default_env_path()
    if not env_path.exists():
        example = bundle_dir() / ".env.example"
        if example.is_file():
            env_path.write_text(example.read_text(encoding="utf-8", errors="ignore"), encoding="utf-8")
        else:
            env_path.write_text(
                "# SkillManage LLM config\n"
                "LLM_BASE_URL=\n"
                "LLM_API_KEY=\n"
                "LLM_MODEL=\n"
                "LLM_TIMEOUT=60\n"
                "LLM_CONCURRENCY=5\n",
                encoding="utf-8",
            )


def apply_runtime_env() -> None:
    """Set process env defaults for packaged desktop runs."""
    ensure_user_dirs()
    os.environ.setdefault("DATA_DIR", str(user_data_dir()))
    os.environ.setdefault("FORCE_HOST_HOME_MOUNT", "0")
    os.environ.setdefault("LLM_ENV_PATH", str(default_env_path()))
    dist = frontend_dist_dir()
    if dist is not None:
        os.environ.setdefault("FRONTEND_DIST", str(dist))
    if os.name == "nt":
        home = os.environ.get("USERPROFILE") or str(Path.home())
        os.environ.setdefault("HOST_HOME", home)
        os.environ.setdefault("HOST_HOME_MOUNT", home)
