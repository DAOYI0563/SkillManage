use crate::contracts::CloudSyncManifest;
use crate::domain::cloud_sync::validate_manifest;
use crate::error::{AppError, AppResult};
use crate::infra::config::validate_webdav_input;
use crate::infra::skill_archive::MAX_ARCHIVE_BYTES;
use crate::ports::webdav::{
    ManifestWriteCondition, RemoteManifest, WebDavTransport, WebDavTransportFactory,
};
use async_trait::async_trait;
use chrono::{DateTime, NaiveDateTime, Utc};
use quick_xml::events::Event;
use quick_xml::reader::Reader;
use reqwest::header::{ETAG, HeaderName, HeaderValue, IF_MATCH, IF_NONE_MATCH};
use reqwest::{Client, Method, Response, StatusCode, Url};
use std::sync::Arc;

#[derive(Clone)]
pub struct WebDavClient {
    client: Client,
    workspace: Url,
    username: String,
    password: String,
}

#[derive(Default)]
pub struct ReqwestWebDavTransportFactory;

impl WebDavTransportFactory for ReqwestWebDavTransportFactory {
    fn connect(
        &self,
        endpoint: &str,
        username: &str,
        password: &str,
    ) -> AppResult<Arc<dyn WebDavTransport>> {
        Ok(Arc::new(WebDavClient::new(endpoint, username, password)?))
    }
}

#[derive(Debug, Clone, Default)]
struct WebDavProperties {
    etag: Option<String>,
    hrefs: Vec<String>,
}

impl WebDavClient {
    pub fn new(endpoint: &str, username: &str, password: &str) -> AppResult<Self> {
        let (endpoint, username) = validate_webdav_input(endpoint, username)?;
        if password.trim().is_empty() {
            return Err(AppError::InvalidInput("WebDAV 密码不能为空".into()));
        }
        let mut parent = Url::parse(&endpoint)
            .map_err(|_| AppError::InvalidInput("WebDAV 地址格式无效".into()))?;
        if !parent.path().ends_with('/') {
            parent.set_path(&format!("{}/", parent.path()));
        }
        let workspace = parent
            .join("SkillManage/")
            .map_err(|_| AppError::InvalidInput("无法创建 WebDAV 专用目录地址".into()))?;
        let client = Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|_| AppError::CloudUnavailable("无法初始化安全 HTTPS 客户端".into()))?;
        Ok(Self {
            client,
            workspace,
            username,
            password: password.to_owned(),
        })
    }

    fn url(&self, relative: &str) -> AppResult<Url> {
        self.workspace
            .join(relative)
            .map_err(|_| AppError::CloudProtocol("WebDAV 专用目录地址无效".into()))
    }

    fn request(&self, method: Method, url: Url) -> reqwest::RequestBuilder {
        self.client
            .request(method, url)
            .basic_auth(&self.username, Some(&self.password))
    }

    async fn ensure_collection(&self, relative: &str) -> AppResult<()> {
        let url = self.url(relative)?;
        let response = self
            .request(webdav_method(b"MKCOL")?, url.clone())
            .send()
            .await
            .map_err(request_error)?;
        match response.status() {
            StatusCode::CREATED => Ok(()),
            StatusCode::METHOD_NOT_ALLOWED => {
                if self.propfind(&url, "0").await?.is_some() {
                    Ok(())
                } else {
                    Err(AppError::CloudProtocol(
                        "WebDAV 专用目录不可访问或不是集合目录".into(),
                    ))
                }
            }
            status => Err(status_error(status, "创建 WebDAV 专用目录")),
        }
    }

    async fn propfind(&self, url: &Url, depth: &str) -> AppResult<Option<WebDavProperties>> {
        let response = self
            .request(webdav_method(b"PROPFIND")?, url.clone())
            .header(HeaderName::from_static("depth"), depth)
            .header("Content-Type", "application/xml; charset=utf-8")
            .body("<?xml version=\"1.0\" encoding=\"utf-8\"?><propfind xmlns=\"DAV:\"><prop><getetag/><href/></prop></propfind>")
            .send()
            .await
            .map_err(request_error)?;
        if response.status() == StatusCode::NOT_FOUND {
            return Ok(None);
        }
        if response.status().as_u16() != 207 {
            return Err(status_error(response.status(), "读取 WebDAV 元数据"));
        }
        let bytes = response.bytes().await.map_err(request_error)?;
        parse_properties(&bytes).map(Some)
    }

    async fn put_bytes(
        &self,
        relative: &str,
        bytes: &[u8],
        condition: Option<(&HeaderName, HeaderValue)>,
        operation: &str,
    ) -> AppResult<Response> {
        let url = self.url(relative)?;
        let mut request = self.request(Method::PUT, url).body(bytes.to_vec());
        if let Some((name, value)) = condition {
            request = request.header(name, value);
        }
        let response = request.send().await.map_err(request_error)?;
        if response.status() == StatusCode::PRECONDITION_FAILED {
            return Err(AppError::CloudPreconditionFailed);
        }
        if !response.status().is_success() {
            return Err(status_error(response.status(), operation));
        }
        Ok(response)
    }

    async fn delete_history(&self, history_id: &str) -> AppResult<()> {
        validate_history_id(history_id)?;
        let response = self
            .request(
                Method::DELETE,
                self.url(&format!("history/{history_id}.json"))?,
            )
            .send()
            .await
            .map_err(request_error)?;
        if response.status().is_success() || response.status() == StatusCode::NOT_FOUND {
            Ok(())
        } else {
            Err(status_error(response.status(), "清理过期云端历史"))
        }
    }
}

#[async_trait]
impl WebDavTransport for WebDavClient {
    async fn ensure_workspace(&self) -> AppResult<()> {
        self.ensure_collection("").await?;
        self.ensure_collection("objects/").await?;
        self.ensure_collection("history/").await
    }

    async fn fetch_manifest(&self) -> AppResult<RemoteManifest> {
        let url = self.url("manifest.json")?;
        let Some(properties) = self.propfind(&url, "0").await? else {
            return Ok(RemoteManifest {
                manifest: CloudSyncManifest::empty(""),
                etag: None,
                exists: false,
            });
        };
        let etag = properties.etag.ok_or_else(|| {
            AppError::CloudProtocol("WebDAV 服务器没有为 manifest.json 返回 ETag".into())
        })?;
        let response = self
            .request(Method::GET, url)
            .send()
            .await
            .map_err(request_error)?;
        if !response.status().is_success() {
            return Err(status_error(response.status(), "读取云端清单"));
        }
        let bytes = response.bytes().await.map_err(request_error)?;
        let manifest = serde_json::from_slice(&bytes)
            .map_err(|_| AppError::CloudProtocol("云端 manifest.json 格式无效".into()))?;
        validate_manifest(&manifest)?;
        Ok(RemoteManifest {
            manifest,
            etag: Some(etag),
            exists: true,
        })
    }

    async fn fetch_object(&self, content_hash: &str) -> AppResult<Vec<u8>> {
        validate_hash(content_hash)?;
        let response = self
            .request(
                Method::GET,
                self.url(&format!("objects/{content_hash}.zip"))?,
            )
            .send()
            .await
            .map_err(request_error)?;
        if !response.status().is_success() {
            return Err(status_error(response.status(), "下载云端 Skill 包"));
        }
        if let Some(size) = response.content_length() {
            ensure_object_size(size, "下载的 Skill 包超过安全上限")?;
        }
        let bytes = response.bytes().await.map_err(request_error)?.to_vec();
        ensure_object_size(bytes.len() as u64, "下载的 Skill 包超过安全上限")?;
        Ok(bytes)
    }

    async fn put_object_if_absent(&self, content_hash: &str, archive: &[u8]) -> AppResult<()> {
        validate_hash(content_hash)?;
        ensure_object_size(archive.len() as u64, "上传的 Skill 包超过安全上限")?;
        let object_url = self.url(&format!("objects/{content_hash}.zip"))?;
        if self.propfind(&object_url, "0").await?.is_some() {
            return Ok(());
        }
        let condition = HeaderValue::from_static("*");
        match self
            .put_bytes(
                &format!("objects/{content_hash}.zip"),
                archive,
                Some((&IF_NONE_MATCH, condition)),
                "上传云端 Skill 包",
            )
            .await
        {
            Ok(_) | Err(AppError::CloudPreconditionFailed) => Ok(()),
            Err(error) => Err(error),
        }
    }

    async fn save_manifest_history(
        &self,
        history_id: &str,
        manifest: &CloudSyncManifest,
    ) -> AppResult<()> {
        validate_history_id(history_id)?;
        let bytes = serde_json::to_vec_pretty(manifest)?;
        match self
            .put_bytes(
                &format!("history/{history_id}.json"),
                &bytes,
                Some((&IF_NONE_MATCH, HeaderValue::from_static("*"))),
                "保存云端历史清单",
            )
            .await
        {
            Ok(_) | Err(AppError::CloudPreconditionFailed) => Ok(()),
            Err(error) => Err(error),
        }
    }

    async fn put_manifest(
        &self,
        manifest: &CloudSyncManifest,
        condition: ManifestWriteCondition,
    ) -> AppResult<Option<String>> {
        validate_manifest(manifest)?;
        let (name, value) = match condition {
            ManifestWriteCondition::Create => (&IF_NONE_MATCH, HeaderValue::from_static("*")),
            ManifestWriteCondition::Match(etag) => {
                let value = HeaderValue::from_str(&etag)
                    .map_err(|_| AppError::CloudProtocol("云端 manifest ETag 格式无效".into()))?;
                (&IF_MATCH, value)
            }
        };
        let bytes = serde_json::to_vec_pretty(manifest)?;
        let response = self
            .put_bytes("manifest.json", &bytes, Some((name, value)), "发布云端清单")
            .await?;
        Ok(response
            .headers()
            .get(ETAG)
            .and_then(|value| value.to_str().ok())
            .map(ToOwned::to_owned))
    }

    async fn cleanup_history_before(&self, cutoff: DateTime<Utc>) -> AppResult<usize> {
        let history_url = self.url("history/")?;
        let Some(properties) = self.propfind(&history_url, "1").await? else {
            return Ok(0);
        };
        let mut removed = 0;
        for href in properties.hrefs {
            let Some(history_id) = history_id_from_href(&history_url, &href) else {
                continue;
            };
            if history_timestamp(&history_id).is_some_and(|timestamp| timestamp < cutoff) {
                self.delete_history(&history_id).await?;
                removed += 1;
            }
        }
        Ok(removed)
    }
}

fn webdav_method(name: &[u8]) -> AppResult<Method> {
    Method::from_bytes(name).map_err(|_| AppError::Internal("WebDAV 方法定义无效".into()))
}

fn request_error(_: reqwest::Error) -> AppError {
    AppError::CloudUnavailable("无法连接 WebDAV 服务器或证书不受系统信任".into())
}

fn status_error(status: StatusCode, operation: &str) -> AppError {
    let detail = format!("{operation} 返回 HTTP {}", status.as_u16());
    match status.as_u16() {
        401 | 403 => AppError::CloudAuthentication(detail),
        408 | 429 | 500..=599 => AppError::CloudUnavailable(detail),
        _ => AppError::CloudProtocol(detail),
    }
}

fn validate_hash(content_hash: &str) -> AppResult<()> {
    if content_hash.len() != 64 || !content_hash.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(AppError::CloudProtocol("云端 Skill 内容哈希无效".into()));
    }
    Ok(())
}

fn ensure_object_size(object_size: u64, message: &str) -> AppResult<()> {
    if object_size > MAX_ARCHIVE_BYTES as u64 {
        return Err(AppError::CloudArchiveUnsafe(message.into()));
    }
    Ok(())
}

fn validate_history_id(history_id: &str) -> AppResult<()> {
    if history_id.is_empty()
        || !history_id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
    {
        return Err(AppError::CloudProtocol("云端历史清单名称无效".into()));
    }
    Ok(())
}

fn parse_properties(xml: &[u8]) -> AppResult<WebDavProperties> {
    let mut reader = Reader::from_reader(xml);
    reader.config_mut().trim_text(true);
    let mut buffer = Vec::new();
    let mut active_tag = None::<Vec<u8>>;
    let mut properties = WebDavProperties::default();
    loop {
        match reader.read_event_into(&mut buffer) {
            Ok(Event::Start(event)) => {
                let local_name = event.local_name().as_ref().to_vec();
                if local_name == b"getetag" || local_name == b"href" {
                    active_tag = Some(local_name);
                }
            }
            Ok(Event::End(_)) => active_tag = None,
            Ok(Event::Text(event)) => {
                let Some(tag) = active_tag.as_deref() else {
                    buffer.clear();
                    continue;
                };
                let value = event
                    .decode()
                    .map_err(|_| AppError::CloudProtocol("WebDAV XML 响应文本无效".into()))?;
                if tag == b"getetag" && properties.etag.is_none() {
                    properties.etag = Some(value.into_owned());
                } else if tag == b"href" {
                    properties.hrefs.push(value.into_owned());
                }
            }
            Ok(Event::Eof) => break,
            Ok(_) => {}
            Err(_) => return Err(AppError::CloudProtocol("WebDAV XML 响应无效".into())),
        }
        buffer.clear();
    }
    Ok(properties)
}

fn history_id_from_href(history_url: &Url, href: &str) -> Option<String> {
    let resolved = Url::parse(href).or_else(|_| history_url.join(href)).ok()?;
    if resolved.scheme() != history_url.scheme()
        || resolved.host_str() != history_url.host_str()
        || resolved.port_or_known_default() != history_url.port_or_known_default()
        || resolved.query().is_some()
        || resolved.fragment().is_some()
    {
        return None;
    }
    let filename = resolved.path().strip_prefix(history_url.path())?;
    if filename.contains('/') || filename.is_empty() {
        return None;
    }
    let history_id = filename.strip_suffix(".json")?;
    validate_history_id(history_id).ok()?;
    Some(history_id.to_owned())
}

fn history_timestamp(history_id: &str) -> Option<DateTime<Utc>> {
    let prefix = history_id.split('-').next()?;
    let naive = NaiveDateTime::parse_from_str(prefix, "%Y%m%dT%H%M%SZ").ok()?;
    Some(DateTime::from_naive_utc_and_offset(naive, Utc))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transport_object_limit_matches_the_shared_archive_limit() {
        let legacy_limit = 64 * 1024 * 1024;
        assert!(ensure_object_size(legacy_limit + 1, "too large").is_ok());
        assert!(matches!(
            ensure_object_size(MAX_ARCHIVE_BYTES as u64 + 1, "too large"),
            Err(AppError::CloudArchiveUnsafe(message)) if message == "too large"
        ));
    }

    #[test]
    fn confines_workspace_to_skillmanage_child_directory() {
        let client = WebDavClient::new(
            "https://dav.example.test/remote.php/dav/files/user",
            "user",
            "password",
        )
        .unwrap();
        assert_eq!(
            client.workspace.as_str(),
            "https://dav.example.test/remote.php/dav/files/user/SkillManage/"
        );
        assert_eq!(
            client.url("objects/abc.zip").unwrap().as_str(),
            "https://dav.example.test/remote.php/dav/files/user/SkillManage/objects/abc.zip"
        );
    }

    #[test]
    fn parses_etag_and_history_hrefs_from_namespaced_propfind() {
        let xml = br#"<?xml version="1.0"?><d:multistatus xmlns:d="DAV:"><d:response><d:href>/root/SkillManage/history/20260722T100000Z-a.json</d:href><d:propstat><d:prop><d:getetag>"etag-1"</d:getetag></d:prop></d:propstat></d:response></d:multistatus>"#;
        let parsed = parse_properties(xml).unwrap();
        let history_url = Url::parse("https://dav.example.test/root/SkillManage/history/").unwrap();
        assert_eq!(parsed.etag.as_deref(), Some("\"etag-1\""));
        assert_eq!(
            history_id_from_href(&history_url, &parsed.hrefs[0]).as_deref(),
            Some("20260722T100000Z-a")
        );
    }

    #[test]
    fn rejects_out_of_scope_history_names() {
        let history_url = Url::parse("https://dav.example.test/root/SkillManage/history/").unwrap();
        assert!(
            history_id_from_href(
                &history_url,
                "/root/SkillManage/history/../../manifest.json"
            )
            .is_none()
        );
        assert!(
            history_id_from_href(
                &history_url,
                "https://other.example.test/root/SkillManage/history/20260722T100000Z-a.json"
            )
            .is_none()
        );
        assert!(validate_hash("not-a-hash").is_err());
    }
}
