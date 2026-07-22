use crate::error::AppResult;
use std::path::{Path, PathBuf};

pub trait FileSystem: Send + Sync {
    fn normalize_input(&self, raw: &str) -> AppResult<PathBuf>;
    fn copy_tree(&self, source: &Path, target: &Path) -> AppResult<()>;
    fn move_tree(&self, source: &Path, target: &Path) -> AppResult<()>;
    fn remove_tree(&self, path: &Path) -> AppResult<()>;
}

pub trait SecretStore: Send + Sync {
    fn get(&self, account: &str) -> AppResult<Option<String>>;
    fn set(&self, account: &str, value: &str) -> AppResult<()>;
    fn delete(&self, account: &str) -> AppResult<()>;
}

pub mod webdav;
