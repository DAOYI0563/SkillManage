use crate::error::{AppError, AppResult};
use crate::ports::FileSystem;
use std::fs;
use std::path::{Component, Path, PathBuf};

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
        Self::copy_dir_recursive(source, target)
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
        fs::remove_dir_all(path)?;
        Ok(())
    }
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
}
