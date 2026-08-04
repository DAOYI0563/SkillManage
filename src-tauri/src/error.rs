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
    #[error("来源文档过大（{0} 字节，最多支持 262144 字节）")]
    DocumentTooLarge(u64),
    #[error("数据库操作失败: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("配置解析失败: {0}")]
    Json(#[from] serde_json::Error),
    #[error("LLM 请求失败: {0}")]
    Llm(String),
    #[error("凭据存储失败: {0}")]
    Credential(String),
    #[error("WebDAV 认证失败: {0}")]
    CloudAuthentication(String),
    #[error("WebDAV 服务不可用: {0}")]
    CloudUnavailable(String),
    #[error("WebDAV 协议错误: {0}")]
    CloudProtocol(String),
    #[error("云端数据已被其他设备更新，请重新预览")]
    CloudPreconditionFailed,
    #[error("云同步预览已过期，请重新预览")]
    CloudPreviewStale,
    #[error("云端 Skill 包不安全: {0}")]
    CloudArchiveUnsafe(String),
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
            Self::DocumentTooLarge(_) => "document_too_large",
            Self::Database(_) => "database_error",
            Self::Json(_) => "json_error",
            Self::Llm(_) => "llm_error",
            Self::Credential(_) => "credential_error",
            Self::CloudAuthentication(_) => "cloud_authentication_failed",
            Self::CloudUnavailable(_) => "cloud_unavailable",
            Self::CloudProtocol(_) => "cloud_protocol_error",
            Self::CloudPreconditionFailed => "cloud_precondition_failed",
            Self::CloudPreviewStale => "cloud_preview_stale",
            Self::CloudArchiveUnsafe(_) => "cloud_archive_unsafe",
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
