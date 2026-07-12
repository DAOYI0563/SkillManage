use crate::error::{AppError, AppResult};
use serde_yaml::Value;
use std::fs;
use std::path::Path;

pub const SYSTEM_DIR: &str = ".system";

pub fn is_system_skill_path(path: &Path) -> bool {
    path.components().any(|part| part.as_os_str() == SYSTEM_DIR)
}

pub fn is_skill_dir(path: &Path) -> bool {
    fs::symlink_metadata(path)
        .map(|meta| meta.is_dir() && !meta.file_type().is_symlink())
        .unwrap_or(false)
        && !is_system_skill_path(path)
        && path.join("SKILL.md").is_file()
}

pub fn parse_skill_md(path: &Path, fallback_name: &str) -> AppResult<(String, String)> {
    let text = fs::read_to_string(path)?;
    let mut name = fallback_name.to_owned();
    let mut description = String::new();
    if let Some(frontmatter) = frontmatter(&text)
        && let Ok(Value::Mapping(map)) = serde_yaml::from_str::<Value>(frontmatter)
    {
        if let Some(value) = map
            .get(Value::String("name".into()))
            .and_then(Value::as_str)
            && !value.trim().is_empty()
        {
            name = value.trim().to_owned();
        }
        if let Some(value) = map.get(Value::String("description".into())) {
            description = match value {
                Value::String(text) => text.trim().to_owned(),
                other => serde_yaml::to_string(other)
                    .map_err(|error| AppError::InvalidInput(error.to_string()))?
                    .trim()
                    .to_owned(),
            };
        }
    }
    Ok((name, description))
}

fn frontmatter(text: &str) -> Option<&str> {
    let rest = text.strip_prefix("---")?;
    let end = rest.find("---")?;
    Some(&rest[..end])
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn parses_frontmatter() {
        let dir = tempdir().unwrap();
        let file = dir.path().join("SKILL.md");
        fs::write(&file, "---\nname: demo\ndescription: 测试技能\n---\n# body").unwrap();
        assert_eq!(
            parse_skill_md(&file, "fallback").unwrap(),
            ("demo".into(), "测试技能".into())
        );
    }

    #[test]
    fn falls_back_without_frontmatter() {
        let dir = tempdir().unwrap();
        let file = dir.path().join("SKILL.md");
        fs::write(&file, "# body").unwrap();
        assert_eq!(
            parse_skill_md(&file, "folder").unwrap(),
            ("folder".into(), String::new())
        );
    }
}
