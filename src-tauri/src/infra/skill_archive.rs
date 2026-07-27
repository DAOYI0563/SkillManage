use crate::error::{AppError, AppResult};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::fs::{self, OpenOptions};
use std::io::{self, Cursor, Write};
use std::path::{Component, Path, PathBuf};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

pub(crate) const MAX_ARCHIVE_BYTES: usize = 128 * 1024 * 1024;
const MAX_UNPACKED_BYTES: u64 = 256 * 1024 * 1024;
const MAX_FILE_COUNT: usize = 10_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillArchive {
    pub content_hash: String,
    pub bytes: Vec<u8>,
}

pub fn package_skill(skill_dir: &Path) -> AppResult<SkillArchive> {
    validate_skill_root(skill_dir)?;
    let mut files = Vec::new();
    collect_files(skill_dir, skill_dir, &mut files)?;
    if files.len() > MAX_FILE_COUNT {
        return Err(AppError::CloudArchiveUnsafe(
            "Skill 文件数量超过安全上限".into(),
        ));
    }

    let mut hasher = Sha256::new();
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .last_modified_time(zip::DateTime::default())
        .unix_permissions(0o644);
    let mut total_size = 0u64;
    for relative in files {
        let name = portable_relative_name(&relative)?;
        let bytes = fs::read(skill_dir.join(&relative))?;
        total_size = total_size.saturating_add(bytes.len() as u64);
        if total_size > MAX_UNPACKED_BYTES {
            return Err(AppError::CloudArchiveUnsafe(
                "Skill 内容超过安全上限".into(),
            ));
        }
        hasher.update(name.as_bytes());
        hasher.update([0]);
        hasher.update(&bytes);
        hasher.update([0xff]);
        writer.start_file(&name, options).map_err(zip_error)?;
        writer.write_all(&bytes)?;
    }
    let bytes = writer.finish().map_err(zip_error)?.into_inner();
    ensure_archive_size(bytes.len(), "压缩后的 Skill 包超过安全上限")?;
    Ok(SkillArchive {
        content_hash: format!("{:x}", hasher.finalize()),
        bytes,
    })
}

pub fn unpack_skill(archive_bytes: &[u8], staging_dir: &Path) -> AppResult<()> {
    ensure_archive_size(archive_bytes.len(), "下载的 Skill 包超过安全上限")?;
    if staging_dir.exists() {
        return Err(AppError::CloudArchiveUnsafe("解包暂存目录必须为空".into()));
    }
    fs::create_dir_all(staging_dir)?;
    let mut archive = ZipArchive::new(Cursor::new(archive_bytes)).map_err(zip_error)?;
    if archive.len() > MAX_FILE_COUNT {
        return Err(AppError::CloudArchiveUnsafe(
            "Skill 包文件数量超过安全上限".into(),
        ));
    }
    let mut seen = BTreeSet::new();
    let mut unpacked = 0u64;
    for index in 0..archive.len() {
        let mut file = archive.by_index(index).map_err(zip_error)?;
        let relative = safe_zip_path(&file)?;
        if !seen.insert(relative.clone()) {
            return Err(AppError::CloudArchiveUnsafe(
                "Skill 包包含重复文件名".into(),
            ));
        }
        if is_zip_symlink(&file) {
            return Err(AppError::CloudArchiveUnsafe(
                "Skill 包包含符号链接或 junction".into(),
            ));
        }
        let output = staging_dir.join(&relative);
        if file.is_dir() {
            fs::create_dir_all(&output)?;
            continue;
        }
        if file.size() > MAX_UNPACKED_BYTES.saturating_sub(unpacked) {
            return Err(AppError::CloudArchiveUnsafe(
                "Skill 包解压后超过安全上限".into(),
            ));
        }
        let parent = output
            .parent()
            .ok_or_else(|| AppError::CloudArchiveUnsafe("Skill 包路径无效".into()))?;
        fs::create_dir_all(parent)?;
        let mut output_file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&output)?;
        let copied = io::copy(&mut file, &mut output_file)?;
        unpacked = unpacked.saturating_add(copied);
        if unpacked > MAX_UNPACKED_BYTES {
            return Err(AppError::CloudArchiveUnsafe(
                "Skill 包解压后超过安全上限".into(),
            ));
        }
    }
    validate_skill_root(staging_dir)
}

fn validate_skill_root(skill_dir: &Path) -> AppResult<()> {
    let metadata = fs::symlink_metadata(skill_dir)?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(AppError::CloudArchiveUnsafe("Skill 必须是普通目录".into()));
    }
    if !skill_dir.join("SKILL.md").is_file() {
        return Err(AppError::CloudArchiveUnsafe("Skill 缺少 SKILL.md".into()));
    }
    reject_links_recursively(skill_dir)
}

fn collect_files(root: &Path, current: &Path, files: &mut Vec<PathBuf>) -> AppResult<()> {
    let metadata = fs::symlink_metadata(current)?;
    if metadata.file_type().is_symlink() {
        return Err(AppError::CloudArchiveUnsafe(
            "Skill 包含符号链接或 junction".into(),
        ));
    }
    if metadata.is_file() {
        let relative = current
            .strip_prefix(root)
            .map_err(|_| AppError::CloudArchiveUnsafe("Skill 文件边界无效".into()))?
            .to_path_buf();
        files.push(relative);
        return Ok(());
    }
    if !metadata.is_dir() {
        return Err(AppError::CloudArchiveUnsafe(
            "Skill 包含不支持的文件类型".into(),
        ));
    }
    let mut entries = fs::read_dir(current)?.collect::<Result<Vec<_>, _>>()?;
    entries.sort_by_key(|entry| entry.file_name().to_string_lossy().to_string());
    for entry in entries {
        if entry.file_name().to_str().is_none() {
            return Err(AppError::CloudArchiveUnsafe(
                "Skill 文件名必须为 UTF-8".into(),
            ));
        }
        collect_files(root, &entry.path(), files)?;
    }
    Ok(())
}

fn portable_relative_name(relative: &Path) -> AppResult<String> {
    let mut parts = Vec::new();
    for component in relative.components() {
        let Component::Normal(part) = component else {
            return Err(AppError::CloudArchiveUnsafe("Skill 包路径无效".into()));
        };
        let value = part
            .to_str()
            .ok_or_else(|| AppError::CloudArchiveUnsafe("Skill 文件名必须为 UTF-8".into()))?;
        if value.contains(['/', '\\']) {
            return Err(AppError::CloudArchiveUnsafe(
                "Skill 文件名包含路径分隔符".into(),
            ));
        }
        parts.push(value);
    }
    if parts.is_empty() {
        return Err(AppError::CloudArchiveUnsafe("Skill 包路径无效".into()));
    }
    Ok(parts.join("/"))
}

fn safe_zip_path(file: &zip::read::ZipFile<'_>) -> AppResult<PathBuf> {
    let name = file.name();
    if name.is_empty() || name.starts_with('/') || name.contains('\\') {
        return Err(AppError::CloudArchiveUnsafe(
            "Skill 包包含不安全路径".into(),
        ));
    }
    let enclosed = file
        .enclosed_name()
        .ok_or_else(|| AppError::CloudArchiveUnsafe("Skill 包包含路径穿越".into()))?;
    if enclosed
        .components()
        .any(|component| !matches!(component, Component::Normal(_)))
    {
        return Err(AppError::CloudArchiveUnsafe(
            "Skill 包包含不安全路径".into(),
        ));
    }
    Ok(enclosed.to_path_buf())
}

fn is_zip_symlink(file: &zip::read::ZipFile<'_>) -> bool {
    file.unix_mode()
        .is_some_and(|mode| mode & 0o170000 == 0o120000)
}

fn reject_links_recursively(path: &Path) -> AppResult<()> {
    for entry in fs::read_dir(path)? {
        let entry = entry?;
        let metadata = fs::symlink_metadata(entry.path())?;
        if metadata.file_type().is_symlink() {
            return Err(AppError::CloudArchiveUnsafe(
                "Skill 包含符号链接或 junction".into(),
            ));
        }
        if metadata.is_dir() {
            reject_links_recursively(&entry.path())?;
        }
    }
    Ok(())
}

fn zip_error(error: zip::result::ZipError) -> AppError {
    AppError::CloudArchiveUnsafe(format!("无法读取 Skill 包: {error}"))
}

fn ensure_archive_size(archive_size: usize, message: &str) -> AppResult<()> {
    if archive_size > MAX_ARCHIVE_BYTES {
        return Err(AppError::CloudArchiveUnsafe(message.into()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn write_skill(root: &Path) {
        fs::create_dir_all(root.join("nested")).unwrap();
        fs::write(root.join("SKILL.md"), "---\nname: demo\n---\n# demo").unwrap();
        fs::write(root.join("nested/readme.txt"), "payload").unwrap();
    }

    #[test]
    fn package_is_content_deterministic_and_round_trips() {
        let temp = tempdir().unwrap();
        let skill = temp.path().join("demo");
        write_skill(&skill);
        let first = package_skill(&skill).unwrap();
        let second = package_skill(&skill).unwrap();
        assert_eq!(first.content_hash, second.content_hash);
        assert_eq!(first.bytes, second.bytes);
        let staging = temp.path().join("staging");
        unpack_skill(&first.bytes, &staging).unwrap();
        assert_eq!(
            fs::read_to_string(staging.join("nested/readme.txt")).unwrap(),
            "payload"
        );
    }

    #[test]
    fn allows_a_128_mib_archive_and_rejects_a_larger_one() {
        assert!(ensure_archive_size(MAX_ARCHIVE_BYTES, "too large").is_ok());
        assert!(matches!(
            ensure_archive_size(MAX_ARCHIVE_BYTES + 1, "too large"),
            Err(AppError::CloudArchiveUnsafe(message)) if message == "too large"
        ));
    }

    #[test]
    fn rejects_path_traversal_archive() {
        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        writer
            .start_file("../escape.txt", SimpleFileOptions::default())
            .unwrap();
        writer.write_all(b"escape").unwrap();
        let bytes = writer.finish().unwrap().into_inner();
        let temp = tempdir().unwrap();
        assert!(matches!(
            unpack_skill(&bytes, &temp.path().join("staging")),
            Err(AppError::CloudArchiveUnsafe(_))
        ));
        assert!(!temp.path().join("escape.txt").exists());
    }

    #[test]
    fn rejects_archive_without_skill_md() {
        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        writer
            .start_file("readme.txt", SimpleFileOptions::default())
            .unwrap();
        writer.write_all(b"missing").unwrap();
        let bytes = writer.finish().unwrap().into_inner();
        let temp = tempdir().unwrap();
        assert!(matches!(
            unpack_skill(&bytes, &temp.path().join("staging")),
            Err(AppError::CloudArchiveUnsafe(_))
        ));
    }
}
