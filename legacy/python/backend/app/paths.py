from __future__ import annotations

import os
import platform
import re
from pathlib import Path


def is_windows() -> bool:
    return platform.system() == "Windows"


def _detect_host_home() -> Path:
    if env := os.getenv("HOST_HOME"):
        return Path(env)
    if is_windows():
        return Path(os.environ.get("USERPROFILE") or Path.home())
    return Path.home()


def _detect_host_home_mount() -> Path:
    if env := os.getenv("HOST_HOME_MOUNT"):
        return Path(env)
    # Docker 约定挂载点；Windows 本机直接用用户主目录，不再走 /host-home。
    if is_windows():
        return _detect_host_home()
    return Path("/host-home")


HOST_HOME = _detect_host_home()
HOST_HOME_MOUNT = _detect_host_home_mount()

_UNC_RE = re.compile(r"^\\\\wsl(?:\.localhost)?\\[^\\]+\\home\\([^\\]+)(.*)$", re.IGNORECASE)
_DRIVE_RE = re.compile(r"^[A-Za-z]:[\\/]")


def uses_host_home_mount() -> bool:
    """Whether API process should rewrite /home/<user> into HOST_HOME_MOUNT."""
    force = os.getenv("FORCE_HOST_HOME_MOUNT")
    if force is not None:
        return force == "1"
    # Docker 默认有 /host-home；本机开发（含 Windows / WSL 直接跑）不强制改写。
    if is_windows():
        return False
    return HOST_HOME_MOUNT.exists() and HOST_HOME_MOUNT != HOST_HOME


def skills_base_dir() -> Path:
    """Directory under which default agent skill trees live."""
    if uses_host_home_mount():
        return HOST_HOME_MOUNT
    return HOST_HOME


def _windows_drive_to_wsl(value: str) -> str | None:
    """If running on Linux/WSL and given a Windows drive path, map to /mnt/<drive>/..."""
    if is_windows():
        return None
    m = re.match(r"^([A-Za-z]):[\\/](.*)$", value)
    if not m:
        return None
    drive, rest = m.group(1).lower(), m.group(2).replace("\\", "/")
    return f"/mnt/{drive}/{rest}".rstrip("/")


def to_storage_path(path: Path | str) -> str:
    """Normalize path for SQLite storage (always POSIX separators).

    Does not resolve Windows drive letters on non-Windows hosts via Path.resolve(),
    because POSIX Path treats 'C:\\foo' as a relative path.
    """
    raw = str(path)

    # Windows drive path form on any host
    if _DRIVE_RE.match(raw):
        mapped = _windows_drive_to_wsl(raw)
        if mapped is not None:
            p = Path(mapped)
            try:
                return p.resolve().as_posix()
            except OSError:
                return mapped.replace("\\", "/")
        p = Path(raw)
        try:
            return p.resolve().as_posix()
        except OSError:
            return Path(os.path.abspath(raw)).as_posix()

    p = Path(raw)
    try:
        p = p.resolve()
    except OSError:
        p = Path(os.path.abspath(str(p)))
    return p.as_posix()


def normalize_input_path(raw: str) -> str:
    """Normalize Linux / Windows / WSL UNC paths into a path visible to the API process.

    - Docker: /home/<user> 可映射到 HOST_HOME_MOUNT (/host-home)
    - WSL 本机: 保留 /home/... 或 /mnt/c/...
    - Windows 本机: 接受 C:\\...、正斜杠写法、~ 展开
    - WSL UNC: \\\\wsl.localhost\\Ubuntu\\home\\user\\...
    """
    value = raw.strip().strip('"').strip("'")
    if not value:
        raise ValueError("路径不能为空")

    # WSL UNC from Windows Explorer / clipboard
    match = _UNC_RE.match(value)
    if match:
        user, rest = match.groups()
        rest = rest.replace("\\", "/")
        if uses_host_home_mount() and user == HOST_HOME.name:
            return to_storage_path(HOST_HOME_MOUNT / rest.lstrip("/"))
        # Running inside WSL: map to native /home/<user>
        if not is_windows():
            return to_storage_path(Path("/home") / user / rest.lstrip("/"))
        # Running on Windows: prefer USERPROFILE when username matches
        if user.lower() == Path.home().name.lower() or user.lower() == HOST_HOME.name.lower():
            return to_storage_path(HOST_HOME / rest.lstrip("/"))
        unc = r"\\wsl$\Ubuntu\home\{0}\{1}".format(user, rest.lstrip("/").replace("/", "\\"))
        return to_storage_path(unc)

    # Non-WSL Windows UNC
    if value.startswith("\\\\") and not value.lower().startswith("\\\\wsl"):
        return value.replace("\\", "/")

    # Windows drive path (C:\\... or C:/...)
    if _DRIVE_RE.match(value):
        mapped = _windows_drive_to_wsl(value)
        if mapped is not None:
            return to_storage_path(mapped)
        cleaned = value.replace("\\", "/")
        p = Path(cleaned)
        try:
            return p.resolve().as_posix()
        except OSError:
            return cleaned

    # Normalize mixed separators for absolute POSIX-like paths
    normalized = value.replace("\\", "/")
    path = Path(normalized).expanduser()

    host_home_posix = str(HOST_HOME).replace("\\", "/")
    path_posix = str(path).replace("\\", "/")
    if path.is_absolute() and path_posix.startswith(host_home_posix + "/"):
        if uses_host_home_mount():
            try:
                rel = Path(path_posix).relative_to(host_home_posix)
            except ValueError:
                rel = path.relative_to(HOST_HOME)
            return to_storage_path(HOST_HOME_MOUNT / rel)

    return to_storage_path(path)


def display_path(path: str) -> str:
    """Map stored path back to a user-friendly host path when possible."""
    p = Path(path)
    if uses_host_home_mount():
        try:
            rel = p.relative_to(HOST_HOME_MOUNT)
            return str(HOST_HOME / rel)
        except ValueError:
            pass
    # Prefer native separators for UI on Windows
    if is_windows():
        return str(Path(path))
    return path.replace("\\", "/")


def default_agent_skill_paths() -> list[tuple[str, str]]:
    """Default (name, skills_path) pairs for Codex / Claude / OpenCode."""
    base = skills_base_dir()
    return [
        ("Codex", to_storage_path(base / ".codex" / "skills")),
        ("Claude", to_storage_path(base / ".claude" / "skills")),
        ("OpenCode", to_storage_path(base / ".config" / "opencode" / "skills")),
    ]


def is_system_skill_path_str(path: str) -> bool:
    # Handle both POSIX and Windows separators without relying on Path.parts of mixed paths
    normalized = path.replace("\\", "/")
    return "/.system/" in f"/{normalized}/" or normalized.endswith("/.system") or "/.system" in Path(normalized).parts
