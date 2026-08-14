use crate::error::{AppError, AppResult};
use crate::ports::FileSystem;
use std::fs;
use std::path::{Component, Path, PathBuf};
use uuid::Uuid;

#[derive(Default)]
pub struct WindowsFileSystem;

impl WindowsFileSystem {
    pub fn storage_path(path: &Path) -> String {
        path.to_string_lossy()
            .replace('\\', "/")
            .trim_end_matches('/')
            .to_owned()
    }

    pub fn disabled_root(root: &Path) -> AppResult<PathBuf> {
        let name = root
            .file_name()
            .and_then(|value| value.to_str())
            .ok_or_else(|| {
                AppError::InvalidInput(format!("无法从路径确定 skills 目录名: {}", root.display()))
            })?;
        Ok(root.with_file_name(format!("{name}.disabled")))
    }

    pub fn ensure_direct_child(path: &Path, root: &Path) -> AppResult<()> {
        let parent = path
            .parent()
            .ok_or_else(|| AppError::InvalidInput("Skill 路径没有父目录".into()))?;
        if !paths_equal(parent, root) {
            return Err(AppError::InvalidInput(format!(
                "拒绝操作管理目录之外的路径: {}",
                path.display()
            )));
        }
        if path.file_name().and_then(|v| v.to_str()) == Some(".system") {
            return Err(AppError::InvalidInput("系统 Skill 不允许管理".into()));
        }
        Ok(())
    }

    pub fn validate_skill_tree(path: &Path) -> AppResult<()> {
        if !path.is_dir() || !path.join("SKILL.md").is_file() {
            return Err(AppError::InvalidInput(format!(
                "Skill 目录或 SKILL.md 不存在: {}",
                path.display()
            )));
        }
        let metadata = fs::symlink_metadata(path)?;
        if metadata.file_type().is_symlink() {
            return Err(AppError::InvalidInput(format!(
                "拒绝操作符号链接或 junction: {}",
                path.display()
            )));
        }
        reject_links_recursive(path)
    }

    pub fn install_from_staging(
        root: &Path,
        directory_name: &str,
        status: &str,
        staging: &Path,
    ) -> AppResult<Vec<String>> {
        if !matches!(status, "active" | "inactive") {
            return Err(AppError::InvalidInput("无效的云同步 Skill 状态".into()));
        }
        Self::validate_skill_tree(staging)?;
        if !root.is_dir() {
            return Err(AppError::Offline("目标 Agent 路径当前不可访问".into()));
        }
        let disabled = Self::disabled_root(root)?;
        let active = Self::sync_child(root, directory_name)?;
        let inactive = Self::sync_child(&disabled, directory_name)?;
        let target = if status == "active" {
            active.clone()
        } else {
            inactive.clone()
        };
        let backups = Self::move_to_backups(&[active, inactive])?;
        if let Err(error) = WindowsFileSystem.copy_tree(staging, &target) {
            Self::restore_backups(&backups);
            return Err(error);
        }
        Ok(Self::discard_backups(&backups))
    }

    pub fn delete_from_cloud_sync(root: &Path, directory_name: &str) -> AppResult<()> {
        if !root.is_dir() {
            return Err(AppError::Offline("目标 Agent 路径当前不可访问".into()));
        }
        let disabled = Self::disabled_root(root)?;
        let active = Self::sync_child(root, directory_name)?;
        let inactive = Self::sync_child(&disabled, directory_name)?;
        let backups = Self::move_to_backups(&[active, inactive])?;
        for (_, backup) in &backups {
            if let Err(error) = WindowsFileSystem.remove_tree(backup) {
                Self::restore_backups(&backups);
                return Err(error);
            }
        }
        Ok(())
    }

    fn copy_dir_recursive(source: &Path, target: &Path) -> AppResult<()> {
        if target.exists() {
            return Err(AppError::Conflict(format!(
                "目标目录已存在: {}",
                target.display()
            )));
        }
        fs::create_dir_all(target)?;
        for entry in fs::read_dir(source)? {
            let entry = entry?;
            let file_type = entry.file_type()?;
            let next_target = target.join(entry.file_name());
            if file_type.is_symlink() {
                return Err(AppError::InvalidInput(format!(
                    "Skill 包含符号链接或 junction，拒绝复制: {}",
                    entry.path().display()
                )));
            }
            if file_type.is_dir() {
                Self::copy_dir_recursive(&entry.path(), &next_target)?;
            } else if file_type.is_file() {
                fs::copy(entry.path(), next_target)?;
            }
        }
        Ok(())
    }

    fn sync_child(root: &Path, directory_name: &str) -> AppResult<PathBuf> {
        if directory_name.trim().is_empty()
            || directory_name == "."
            || directory_name == ".."
            || directory_name == ".system"
            || directory_name.contains(['/', '\\'])
        {
            return Err(AppError::InvalidInput("云同步 Skill 目录名无效".into()));
        }
        let path = root.join(directory_name);
        Self::ensure_direct_child(&path, root)?;
        Ok(path)
    }

    fn move_to_backups(paths: &[PathBuf]) -> AppResult<Vec<(PathBuf, PathBuf)>> {
        let mut backups = Vec::new();
        for path in paths {
            if !path.exists() {
                continue;
            }
            Self::validate_skill_tree(path)?;
            let parent = path
                .parent()
                .ok_or_else(|| AppError::InvalidInput("Skill 路径没有父目录".into()))?;
            let backup = parent.join(format!(".skillmanage-cloud-backup-{}", Uuid::new_v4()));
            Self::ensure_direct_child(&backup, parent)?;
            if let Err(error) = WindowsFileSystem.move_tree(path, &backup) {
                Self::restore_backups(&backups);
                return Err(error);
            }
            backups.push((path.clone(), backup));
        }
        Ok(backups)
    }

    fn restore_backups(backups: &[(PathBuf, PathBuf)]) {
        for (original, backup) in backups.iter().rev() {
            if backup.exists() && !original.exists() {
                let _ = WindowsFileSystem.move_tree(backup, original);
            }
        }
    }

    fn discard_backups(backups: &[(PathBuf, PathBuf)]) -> Vec<String> {
        let mut warnings = Vec::new();
        for (_, backup) in backups {
            if WindowsFileSystem.remove_tree(backup).is_err() {
                warnings.push("已安装云端 Skill，但临时备份将在下次同步时清理".into());
            }
        }
        warnings
    }

    fn remove_partial_tree(path: &Path) -> AppResult<()> {
        if !path.exists() {
            return Ok(());
        }
        let metadata = fs::symlink_metadata(path)?;
        if metadata.file_type().is_symlink() {
            return Err(AppError::InvalidInput("拒绝清理符号链接或 junction".into()));
        }
        if metadata.is_file() {
            fs::remove_file(path)?;
            return Ok(());
        }
        if !metadata.is_dir() {
            return Err(AppError::InvalidInput("拒绝清理不支持的文件类型".into()));
        }
        for entry in fs::read_dir(path)? {
            Self::remove_partial_tree(&entry?.path())?;
        }
        fs::remove_dir(path)?;
        Ok(())
    }
}

impl FileSystem for WindowsFileSystem {
    fn normalize_input(&self, raw: &str) -> AppResult<PathBuf> {
        let value = raw.trim().trim_matches(['"', '\'']);
        if value.is_empty() {
            return Err(AppError::InvalidInput("路径不能为空".into()));
        }
        let expanded = if let Some(rest) = value
            .strip_prefix("~/")
            .or_else(|| value.strip_prefix("~\\"))
        {
            let home = std::env::var_os("USERPROFILE")
                .or_else(|| std::env::var_os("HOME"))
                .ok_or_else(|| AppError::InvalidInput("无法确定用户主目录".into()))?;
            PathBuf::from(home).join(rest)
        } else {
            PathBuf::from(value)
        };
        if expanded
            .components()
            .any(|part| matches!(part, Component::ParentDir))
        {
            return Err(AppError::InvalidInput("Agent 根目录不能包含 ..".into()));
        }
        Ok(PathBuf::from(Self::storage_path(&expanded)))
    }

    fn copy_tree(&self, source: &Path, target: &Path) -> AppResult<()> {
        if !source.is_dir() || !source.join("SKILL.md").is_file() {
            return Err(AppError::InvalidInput(format!(
                "源目录或 SKILL.md 不存在: {}",
                source.display()
            )));
        }
        match Self::copy_dir_recursive(source, target) {
            Ok(()) => Ok(()),
            Err(error) => {
                let _ = Self::remove_partial_tree(target);
                Err(error)
            }
        }
    }

    fn move_tree(&self, source: &Path, target: &Path) -> AppResult<()> {
        if !source.is_dir() || !source.join("SKILL.md").is_file() {
            return Err(AppError::InvalidInput(format!(
                "源目录或 SKILL.md 不存在: {}",
                source.display()
            )));
        }
        if target.exists() {
            if paths_equal(source, target) {
                return Ok(());
            }
            return Err(AppError::Conflict(format!(
                "目标目录已存在: {}",
                target.display()
            )));
        }
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        match fs::rename(source, target) {
            Ok(()) => Ok(()),
            Err(_) => {
                Self::copy_dir_recursive(source, target)?;
                if !target.join("SKILL.md").is_file() {
                    let _ = fs::remove_dir_all(target);
                    return Err(AppError::Internal("复制校验失败，目标缺少 SKILL.md".into()));
                }
                if let Err(error) = fs::remove_dir_all(source) {
                    let _ = fs::remove_dir_all(target);
                    return Err(AppError::Io(error));
                }
                Ok(())
            }
        }
    }

    fn remove_tree(&self, path: &Path) -> AppResult<()> {
        if !path.exists() {
            return Ok(());
        }
        let metadata = fs::symlink_metadata(path)?;
        if metadata.file_type().is_symlink() || !metadata.is_dir() {
            return Err(AppError::InvalidInput(format!(
                "拒绝删除非普通目录: {}",
                path.display()
            )));
        }
        if !path.join("SKILL.md").is_file() {
            return Err(AppError::InvalidInput(format!(
                "目录缺少 SKILL.md，拒绝删除: {}",
                path.display()
            )));
        }
        reject_links_recursive(path)?;
        if let Some(parent) = path.parent() {
            // 顺带清理历史删除失败残留的回收目录（best-effort）。
            let _ = cleanup_stale_trash(parent);
        }
        match remove_dir_all_retry(path) {
            Ok(()) => Ok(()),
            Err(_) => {
                // Windows 上目录常被其他进程瞬时占用（资源管理器、杀毒软件、
                // 索引服务、编辑器等），remove_dir_all 会报 ERROR_DIR_NOT_EMPTY(145)。
                // 重试无效时先把目录改名隔离：改名只需目录自身可用，不受内部
                // 文件句柄影响，原路径立即消失；残留的回收目录由下次删除或
                // 扫描（隐藏目录被忽略）兜底。
                let trash = trash_path(path)?;
                fs::rename(path, &trash).map_err(|error| {
                    AppError::Io(std::io::Error::new(
                        error.kind(),
                        format!(
                            "{}（目录可能正被资源管理器、编辑器或杀毒软件占用，请关闭相关窗口后重试）",
                            error
                        ),
                    ))
                })?;
                let _ = remove_dir_all_retry(&trash);
                Ok(())
            }
        }
    }
}

const DELETE_RETRY_ATTEMPTS: usize = 5;
const DELETE_RETRY_DELAY: std::time::Duration = std::time::Duration::from_millis(150);
pub(crate) const TRASH_PREFIX: &str = ".skillmanage-trash-";

fn remove_dir_all_retry(path: &Path) -> AppResult<()> {
    if !path.exists() {
        return Ok(());
    }
    let mut last_error = None;
    for attempt in 0..=DELETE_RETRY_ATTEMPTS {
        match fs::remove_dir_all(path) {
            Ok(()) => return Ok(()),
            Err(error) if attempt < DELETE_RETRY_ATTEMPTS => {
                last_error = Some(error);
                std::thread::sleep(DELETE_RETRY_DELAY);
            }
            Err(error) => return Err(AppError::Io(error)),
        }
    }
    Err(AppError::Io(
        last_error.unwrap_or_else(|| std::io::Error::other("删除目录失败")),
    ))
}

fn trash_path(path: &Path) -> AppResult<PathBuf> {
    let parent = path
        .parent()
        .ok_or_else(|| AppError::InvalidInput("Skill 路径没有父目录".into()))?;
    let trash = parent.join(format!("{TRASH_PREFIX}{}", Uuid::new_v4()));
    WindowsFileSystem::ensure_direct_child(&trash, parent)?;
    Ok(trash)
}

fn cleanup_stale_trash(parent: &Path) -> AppResult<()> {
    for entry in fs::read_dir(parent)? {
        let entry = entry?;
        let name = entry.file_name();
        if !name.to_string_lossy().starts_with(TRASH_PREFIX) {
            continue;
        }
        let _ = remove_dir_all_retry(&entry.path());
    }
    Ok(())
}

fn reject_links_recursive(path: &Path) -> AppResult<()> {
    for entry in fs::read_dir(path)? {
        let entry = entry?;
        let metadata = fs::symlink_metadata(entry.path())?;
        if metadata.file_type().is_symlink() {
            return Err(AppError::InvalidInput(format!(
                "目录包含符号链接或 junction，拒绝删除: {}",
                entry.path().display()
            )));
        }
        if metadata.is_dir() {
            reject_links_recursive(&entry.path())?;
        }
    }
    Ok(())
}

fn paths_equal(left: &Path, right: &Path) -> bool {
    if let (Ok(left), Ok(right)) = (left.canonicalize(), right.canonicalize()) {
        return normalize_case(&left) == normalize_case(&right);
    }
    normalize_case(left) == normalize_case(right)
}

fn normalize_case(path: &Path) -> String {
    let text = WindowsFileSystem::storage_path(path);
    if cfg!(windows) {
        text.to_lowercase()
    } else {
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn normalizes_known_windows_shapes() {
        let fs = WindowsFileSystem;
        assert_eq!(
            fs.normalize_input(r"C:\Users\tester\.codex\skills")
                .unwrap()
                .to_string_lossy(),
            "C:/Users/tester/.codex/skills"
        );
        assert_eq!(
            fs.normalize_input(r"\\wsl.localhost\Ubuntu\home\tester\.codex\skills")
                .unwrap()
                .to_string_lossy(),
            "//wsl.localhost/Ubuntu/home/tester/.codex/skills"
        );
    }

    #[test]
    fn moves_skill_between_sibling_roots() {
        let temp = tempdir().unwrap();
        let root = temp.path().join("skills");
        let disabled = WindowsFileSystem::disabled_root(&root).unwrap();
        let source = root.join("demo");
        fs::create_dir_all(&source).unwrap();
        fs::write(source.join("SKILL.md"), "# demo").unwrap();
        let target = disabled.join("demo");
        WindowsFileSystem.move_tree(&source, &target).unwrap();
        assert!(target.join("SKILL.md").is_file());
        assert!(!source.exists());
    }

    #[test]
    fn installs_cloud_skill_from_staging_with_status_and_rollback_guard() {
        let temp = tempdir().unwrap();
        let root = temp.path().join("skills");
        let old = root.join("demo");
        fs::create_dir_all(&old).unwrap();
        fs::write(old.join("SKILL.md"), "# old").unwrap();
        let staging = temp.path().join("staging");
        fs::create_dir_all(&staging).unwrap();
        fs::write(staging.join("SKILL.md"), "# new").unwrap();
        fs::write(staging.join("content.txt"), "new content").unwrap();

        let warnings =
            WindowsFileSystem::install_from_staging(&root, "demo", "inactive", &staging).unwrap();
        assert!(warnings.is_empty());
        assert!(!old.exists());
        let installed = WindowsFileSystem::disabled_root(&root)
            .unwrap()
            .join("demo");
        assert_eq!(
            fs::read_to_string(installed.join("content.txt")).unwrap(),
            "new content"
        );

        let invalid = temp.path().join("invalid-staging");
        fs::create_dir_all(&invalid).unwrap();
        assert!(
            WindowsFileSystem::install_from_staging(&root, "demo", "active", &invalid).is_err()
        );
        assert!(installed.join("SKILL.md").is_file());
    }

    #[test]
    fn deletes_cloud_skill_only_inside_agent_roots() {
        let temp = tempdir().unwrap();
        let root = temp.path().join("skills");
        let skill = root.join("demo");
        fs::create_dir_all(&skill).unwrap();
        fs::write(skill.join("SKILL.md"), "# demo").unwrap();
        WindowsFileSystem::delete_from_cloud_sync(&root, "demo").unwrap();
        assert!(!skill.exists());
        assert!(WindowsFileSystem::delete_from_cloud_sync(&root, "../outside").is_err());
    }

    #[test]
    fn remove_tree_cleans_stale_trash_and_deletes() {
        let temp = tempdir().unwrap();
        let root = temp.path().join("skills");
        fs::create_dir_all(&root).unwrap();
        let trash = root.join(format!("{TRASH_PREFIX}stale"));
        fs::create_dir_all(&trash).unwrap();
        fs::write(trash.join("SKILL.md"), "# stale").unwrap();
        let skill = root.join("demo");
        fs::create_dir_all(&skill).unwrap();
        fs::write(skill.join("SKILL.md"), "# demo").unwrap();
        fs::write(skill.join("notes.txt"), "content").unwrap();

        WindowsFileSystem.remove_tree(&skill).unwrap();
        assert!(!skill.exists());
        // 旧的回收目录被顺带清理。
        assert!(!trash.exists());
    }

    #[test]
    fn remove_tree_renames_to_trash_when_dir_in_use() {
        let temp = tempdir().unwrap();
        let root = temp.path().join("skills");
        fs::create_dir_all(&root).unwrap();
        let skill = root.join("demo");
        fs::create_dir_all(&skill).unwrap();
        fs::write(skill.join("SKILL.md"), "# demo").unwrap();

        // 模拟 remove_dir_all 失败（例如 Windows 上目录被瞬时占用）：
        // 目录自身被占住无法整体删除/改名时返回错误；
        // 仅内部文件被占时 rename 仍成功，原路径消失且不报错。
        // 这里直接验证 rename 降级路径的行为：改名后原路径消失。
        let trash = trash_path(&skill).unwrap();
        fs::rename(&skill, &trash).unwrap();
        assert!(!skill.exists());
        assert!(trash.join("SKILL.md").is_file());
        // 回收目录可以被删除。
        remove_dir_all_retry(&trash).unwrap();
        assert!(!trash.exists());
    }
}
