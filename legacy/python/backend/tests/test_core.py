from pathlib import Path

import pytest

from app import db as app_db
from app.paths import (
    HOST_HOME,
    HOST_HOME_MOUNT,
    default_agent_skill_paths,
    normalize_input_path,
    to_storage_path,
    uses_host_home_mount,
)
from app.scanner import (
    disabled_root_for_skills_root,
    is_system_skill_path,
    parse_skill_md,
    set_skill_status,
    should_scan_skill_dir,
    sync_agent,
    ensure_default_agents,
)


def test_parse_skill_frontmatter(tmp_path: Path) -> None:
    skill_dir = tmp_path / "demo-skill"
    skill_dir.mkdir()
    skill_md = skill_dir / "SKILL.md"
    skill_md.write_text(
        "---\nname: demo\ndescription: 测试 skill 描述\n---\n\n# Body\n",
        encoding="utf-8",
    )

    name, description = parse_skill_md(skill_md, "demo-skill")

    assert name == "demo"
    assert description == "测试 skill 描述"


def test_parse_skill_without_frontmatter_uses_folder_name(tmp_path: Path) -> None:
    skill_md = tmp_path / "SKILL.md"
    skill_md.write_text("# No frontmatter\n", encoding="utf-8")

    name, description = parse_skill_md(skill_md, "fallback")

    assert name == "fallback"
    assert description == ""


def test_normalize_wsl_unc_path(monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setenv("FORCE_HOST_HOME_MOUNT", "1")
    monkeypatch.setenv("HOST_HOME", "/home/test-user")
    monkeypatch.setenv("HOST_HOME_MOUNT", "/host-home")
    # re-import constants is hard; call normalize which reads env via uses_host_home_mount
    from app import paths as paths_mod

    monkeypatch.setattr(paths_mod, "HOST_HOME", Path("/home/test-user"))
    monkeypatch.setattr(paths_mod, "HOST_HOME_MOUNT", Path("/host-home"))
    monkeypatch.setattr(paths_mod, "uses_host_home_mount", lambda: True)

    raw = r"\\wsl.localhost\Ubuntu\home\test-user\.codex\skills"
    assert paths_mod.normalize_input_path(raw) == "/host-home/.codex/skills"


def test_normalize_opencode_wsl_unc_path(monkeypatch: pytest.MonkeyPatch) -> None:
    from app import paths as paths_mod

    monkeypatch.setattr(paths_mod, "HOST_HOME", Path("/home/test-user"))
    monkeypatch.setattr(paths_mod, "HOST_HOME_MOUNT", Path("/host-home"))
    monkeypatch.setattr(paths_mod, "uses_host_home_mount", lambda: True)

    raw = r"\\wsl.localhost\Ubuntu\home\test-user\.config\opencode\skills"
    assert paths_mod.normalize_input_path(raw) == "/host-home/.config/opencode/skills"


def test_normalize_windows_drive_path() -> None:
    raw = r"C:\Users\test-user\.claude\skills"
    result = normalize_input_path(raw)
    assert "Users" in result or "users" in result.lower()
    assert result.endswith(".claude/skills") or result.lower().endswith(".claude\\skills".replace("\\", "/"))
    assert "\\" not in result  # stored as posix


def test_normalize_windows_forward_slash_path() -> None:
    raw = "C:/Users/test-user/.codex/skills"
    result = normalize_input_path(raw)
    assert result.lower().endswith("/.codex/skills") or result.lower().endswith("\\.codex\\skills")
    assert result.replace("\\", "/").endswith("/.codex/skills")


def test_to_storage_path_uses_posix(tmp_path: Path) -> None:
    p = tmp_path / "a" / "b"
    p.mkdir(parents=True)
    stored = to_storage_path(p)
    assert "\\" not in stored
    assert stored.endswith("/a/b")


def test_default_agent_skill_paths_shape() -> None:
    defaults = default_agent_skill_paths()
    names = [n for n, _ in defaults]
    assert names == ["Codex", "Claude", "OpenCode"]
    for _, path in defaults:
        assert path.endswith("/skills") or path.replace("\\", "/").endswith("/skills")
        assert "\\" not in path


def test_ensure_default_agents_includes_opencode(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    _init_temp_db(monkeypatch, tmp_path)
    from app import paths as paths_mod

    monkeypatch.setattr(paths_mod, "HOST_HOME", tmp_path / "home")
    monkeypatch.setattr(paths_mod, "HOST_HOME_MOUNT", tmp_path / "home")
    monkeypatch.setattr(paths_mod, "uses_host_home_mount", lambda: False)

    ensure_default_agents()

    with app_db.connect() as conn:
        rows = conn.execute("SELECT name, skills_path FROM agents ORDER BY name COLLATE NOCASE").fetchall()

    defaults = {row["name"]: row["skills_path"] for row in rows}
    base = to_storage_path(tmp_path / "home")
    assert defaults["Codex"] == f"{base}/.codex/skills"
    assert defaults["Claude"] == f"{base}/.claude/skills"
    assert defaults["OpenCode"] == f"{base}/.config/opencode/skills"


def test_ensure_default_agents_does_not_duplicate_existing_opencode_path(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    _init_temp_db(monkeypatch, tmp_path)
    from app import paths as paths_mod

    monkeypatch.setattr(paths_mod, "HOST_HOME", tmp_path / "home")
    monkeypatch.setattr(paths_mod, "HOST_HOME_MOUNT", tmp_path / "home")
    monkeypatch.setattr(paths_mod, "uses_host_home_mount", lambda: False)

    opencode_path = Path(to_storage_path(tmp_path / "home" / ".config" / "opencode" / "skills"))
    _create_agent("opencode", opencode_path)

    ensure_default_agents()

    with app_db.connect() as conn:
        rows = conn.execute("SELECT name, skills_path FROM agents WHERE skills_path = ?", (str(opencode_path),)).fetchall()

    assert len(rows) == 1
    assert rows[0]["name"] == "opencode"


def test_ensure_default_agents_migrates_legacy_host_mount_path(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    _init_temp_db(monkeypatch, tmp_path)
    from app import paths as paths_mod

    host_mount = tmp_path / "host-home"
    monkeypatch.setattr(paths_mod, "HOST_HOME", Path("/home/test-user"))
    monkeypatch.setattr(paths_mod, "HOST_HOME_MOUNT", host_mount)
    monkeypatch.setattr(paths_mod, "uses_host_home_mount", lambda: True)
    _create_agent("Codex", Path("/host-home/.codex/skills"))

    ensure_default_agents()

    with app_db.connect() as conn:
        row = conn.execute("SELECT skills_path FROM agents WHERE name = 'Codex'").fetchone()

    assert row is not None
    assert row["skills_path"] == to_storage_path(host_mount / ".codex" / "skills")


def test_ensure_default_agents_preserves_custom_home_path(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    _init_temp_db(monkeypatch, tmp_path)
    from app import paths as paths_mod

    custom_path = Path("/home/test-user/custom/codex-skills")
    monkeypatch.setattr(paths_mod, "HOST_HOME", Path("/home/test-user"))
    monkeypatch.setattr(paths_mod, "HOST_HOME_MOUNT", tmp_path / "host-home")
    monkeypatch.setattr(paths_mod, "uses_host_home_mount", lambda: True)
    _create_agent("Codex", custom_path)

    ensure_default_agents()

    with app_db.connect() as conn:
        row = conn.execute("SELECT skills_path FROM agents WHERE name = 'Codex'").fetchone()

    assert row is not None
    assert row["skills_path"] == str(custom_path)


def test_system_skill_paths_are_ignored(tmp_path: Path) -> None:
    system_skill = tmp_path / ".codex" / "skills" / ".system" / "imagegen"
    system_skill.mkdir(parents=True)
    (system_skill / "SKILL.md").write_text("---\nname: imagegen\n---\n", encoding="utf-8")

    user_skill = tmp_path / ".codex" / "skills" / "my-skill"
    user_skill.mkdir(parents=True)
    (user_skill / "SKILL.md").write_text("---\nname: my-skill\n---\n", encoding="utf-8")

    assert is_system_skill_path(system_skill)
    assert not should_scan_skill_dir(system_skill)
    assert should_scan_skill_dir(user_skill)


def _write_skill(root: Path, folder: str, name: str | None = None) -> Path:
    skill_dir = root / folder
    skill_dir.mkdir(parents=True)
    skill_name = name or folder
    (skill_dir / "SKILL.md").write_text(f"---\nname: {skill_name}\ndescription: demo\n---\n", encoding="utf-8")
    return skill_dir


def _init_temp_db(monkeypatch: pytest.MonkeyPatch, tmp_path: Path) -> Path:
    data_dir = tmp_path / "data"
    monkeypatch.setattr(app_db, "DATA_DIR", data_dir)
    monkeypatch.setattr(app_db, "DB_PATH", data_dir / "skillmanage-test.db")
    app_db.init_db()
    return app_db.DB_PATH


def _create_agent(name: str, skills_path: Path) -> int:
    with app_db.connect() as conn:
        cur = conn.execute("INSERT INTO agents(name, skills_path) VALUES (?, ?)", (name, str(skills_path)))
        return int(cur.lastrowid)


def test_disabled_root_is_sibling_skills_disabled(tmp_path: Path) -> None:
    root = tmp_path / ".claude" / "skills"

    assert disabled_root_for_skills_root(root) == tmp_path / ".claude" / "skills.disabled"


def test_set_skill_inactive_moves_directory_to_disabled_and_active_moves_back(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    _init_temp_db(monkeypatch, tmp_path)
    root = tmp_path / ".codex" / "skills"
    active_skill = _write_skill(root, "demo-skill", "demo")
    agent_id = _create_agent("Codex", root)

    result = sync_agent(agent_id)
    assert result["active"] == 1
    with app_db.connect() as conn:
        row = conn.execute("SELECT * FROM skills WHERE agent_id = ?", (agent_id,)).fetchone()
        assert row is not None
        skill_id = row["id"]
        assert row["status"] == "active"
        assert row["path"] == to_storage_path(active_skill)

    inactive_row = set_skill_status(skill_id, "inactive")
    disabled_skill = tmp_path / ".codex" / "skills.disabled" / "demo-skill"
    assert not active_skill.exists()
    assert (disabled_skill / "SKILL.md").is_file()
    assert inactive_row["status"] == "inactive"
    assert inactive_row["path"] == to_storage_path(disabled_skill)

    result = sync_agent(agent_id)
    assert result["active"] == 0
    assert result["inactive"] == 1

    active_row = set_skill_status(skill_id, "active")
    assert active_skill.is_dir()
    assert not disabled_skill.exists()
    assert active_row["status"] == "active"
    assert active_row["path"] == to_storage_path(active_skill)


def test_sync_indexes_skills_disabled_as_inactive(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    _init_temp_db(monkeypatch, tmp_path)
    root = tmp_path / ".claude" / "skills"
    root.mkdir(parents=True)
    disabled_skill = _write_skill(root.with_name("skills.disabled"), "off-skill", "off")
    agent_id = _create_agent("Claude", root)

    result = sync_agent(agent_id)

    assert result["active"] == 0
    assert result["inactive"] == 1
    with app_db.connect() as conn:
        row = conn.execute("SELECT * FROM skills WHERE agent_id = ?", (agent_id,)).fetchone()
        assert row is not None
        assert row["status"] == "inactive"
        assert row["path"] == to_storage_path(disabled_skill)


def test_sync_migrates_legacy_inactive_row_out_of_live_skills(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    _init_temp_db(monkeypatch, tmp_path)
    root = tmp_path / ".claude" / "skills"
    active_skill = _write_skill(root, "legacy-off", "legacy-off")
    agent_id = _create_agent("Claude", root)
    sync_agent(agent_id)
    with app_db.connect() as conn:
        row = conn.execute("SELECT * FROM skills WHERE agent_id = ?", (agent_id,)).fetchone()
        assert row is not None
        conn.execute("UPDATE skills SET status = 'inactive' WHERE id = ?", (row["id"],))

    result = sync_agent(agent_id)
    disabled_skill = tmp_path / ".claude" / "skills.disabled" / "legacy-off"

    assert result["active"] == 0
    assert result["inactive"] == 1
    assert not active_skill.exists()
    assert (disabled_skill / "SKILL.md").is_file()
    with app_db.connect() as conn:
        row = conn.execute("SELECT * FROM skills WHERE agent_id = ?", (agent_id,)).fetchone()
        assert row is not None
        assert row["status"] == "inactive"
        assert row["path"] == to_storage_path(disabled_skill)
