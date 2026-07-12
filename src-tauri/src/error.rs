use crate::contracts::AppErrorPayload;
use serde::Serialize;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("{0}")]
    InvalidInput(String),
    #[error("{0}")]
    NotFound(String),
    #[error("{0}")]
    Conflict(String),
    #[error("{0}")]
    Offline(String),
    #[error("文件操作失败: {0}")]
    Io(#[from] std::io::Error),
    #[error("数据库操作失败: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("配置解析失败: {0}")]
    Json(#[from] serde_json::Error),
    #[error("LLM 请求失败: {0}")]
    Llm(String),
    #[error("凭据存储失败: {0}")]
    Credential(String),
    #[error("内部错误: {0}")]
    Internal(String),
}

impl AppError {
    fn code(&self) -> &'static str {
        match self {
            Self::InvalidInput(_) => "invalid_input",
            Self::NotFound(_) => "not_found",
            Self::Conflict(_) => "conflict",
            Self::Offline(_) => "offline",
            Self::Io(_) => "io_error",
            Self::Database(_) => "database_error",
            Self::Json(_) => "json_error",
            Self::Llm(_) => "llm_error",
            Self::Credential(_) => "credential_error",
            Self::Internal(_) => "internal_error",
        }
    }
}

impl Serialize for AppError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        AppErrorPayload {
            code: self.code().to_owned(),
            message: self.to_string(),
        }
        .serialize(serializer)
    }
}

pub type AppResult<T> = Result<T, AppError>;
