use crate::contracts::CloudSyncManifest;
use crate::error::AppResult;
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use std::sync::Arc;

#[derive(Debug, Clone)]
pub struct RemoteManifest {
    pub manifest: CloudSyncManifest,
    pub etag: Option<String>,
    pub exists: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ManifestWriteCondition {
    Create,
    Match(String),
}

#[async_trait]
pub trait WebDavTransport: Send + Sync {
    async fn ensure_workspace(&self) -> AppResult<()>;
    async fn fetch_manifest(&self) -> AppResult<RemoteManifest>;
    async fn fetch_object(&self, content_hash: &str) -> AppResult<Vec<u8>>;
    async fn put_object_if_absent(&self, content_hash: &str, archive: &[u8]) -> AppResult<()>;
    async fn save_manifest_history(
        &self,
        history_id: &str,
        manifest: &CloudSyncManifest,
    ) -> AppResult<()>;
    async fn put_manifest(
        &self,
        manifest: &CloudSyncManifest,
        condition: ManifestWriteCondition,
    ) -> AppResult<Option<String>>;
    async fn cleanup_history_before(&self, cutoff: DateTime<Utc>) -> AppResult<usize>;
}

pub trait WebDavTransportFactory: Send + Sync {
    fn connect(
        &self,
        endpoint: &str,
        username: &str,
        password: &str,
    ) -> AppResult<Arc<dyn WebDavTransport>>;
}
