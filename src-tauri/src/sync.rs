//! WebDAV 明文同步（学习数据、期末进度、数苑模板/试卷/图片）。
//! 账号密码、学校登录 token、HAR 与 WebDAV 密码自身永不进入同步目录。
use crate::secrets;
use crate::storage::{atomic_write_json, now_iso, read_json};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub const SYNC_CONFIG_FILE: &str = "sync_config.json";
pub const SYNC_STATE_FILE: &str = "sync_state.json";
pub const SYNC_SECRET_KEY: &str = "webdav_password";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncConfig {
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub username: String,
    #[serde(default = "default_path")]
    pub remote_path: String,
    #[serde(default = "default_true")]
    pub auto_sync: bool,
}

fn default_path() -> String {
    "/FinalReview/".into()
}

fn default_true() -> bool {
    true
}

impl Default for SyncConfig {
    fn default() -> Self {
        Self {
            url: String::new(),
            username: String::new(),
            remote_path: default_path(),
            auto_sync: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncState {
    #[serde(default)]
    pub last_sync_at: Option<String>,
    #[serde(default)]
    pub last_error: Option<String>,
    #[serde(default)]
    pub last_summary: Option<String>,
    #[serde(default)]
    pub conflicts: Vec<Value>,
}

impl Default for SyncState {
    fn default() -> Self {
        Self {
            last_sync_at: None,
            last_error: None,
            last_summary: None,
            conflicts: Vec::new(),
        }
    }
}

pub fn config_path(data_dir: &Path) -> PathBuf {
    data_dir.join(SYNC_CONFIG_FILE)
}
pub fn state_path(data_dir: &Path) -> PathBuf {
    data_dir.join(SYNC_STATE_FILE)
}

pub fn load_config(data_dir: &Path) -> SyncConfig {
    read_json(&config_path(data_dir))
        .and_then(|v| serde_json::from_value(v).ok())
        .unwrap_or_default()
}

pub fn save_config(data_dir: &Path, cfg: &SyncConfig) -> Result<(), String> {
    let v = serde_json::to_value(cfg).map_err(|e| e.to_string())?;
    atomic_write_json(&config_path(data_dir), &v)
}

pub fn load_state(data_dir: &Path) -> SyncState {
    read_json(&state_path(data_dir))
        .and_then(|v| serde_json::from_value(v).ok())
        .unwrap_or_default()
}

pub fn save_state(data_dir: &Path, st: &SyncState) -> Result<(), String> {
    let v = serde_json::to_value(st).map_err(|e| e.to_string())?;
    atomic_write_json(&state_path(data_dir), &v)
}

pub fn sync_config_view(data_dir: &Path) -> Value {
    let cfg = load_config(data_dir);
    let has_password = matches!(secrets::secret_load(data_dir, SYNC_SECRET_KEY), Ok(Some(b)) if !b.is_empty());
    let st = load_state(data_dir);
    json!({
        "ok": true,
        "config": {
            "url": cfg.url,
            "username": cfg.username,
            "remote_path": cfg.remote_path,
            "auto_sync": cfg.auto_sync,
            "has_password": has_password,
        },
        "status": st,
    })
}

pub fn save_config_from_value(data_dir: &Path, value: &Value) -> Result<Value, String> {
    let mut cfg = load_config(data_dir);
    if let Some(v) = value.get("url").and_then(|x| x.as_str()) {
        let u = v.trim().trim_end_matches('/');
        if !u.is_empty() && !(u.starts_with("https://") || u.starts_with("http://")) {
            return Err("WebDAV 地址必须以 http:// 或 https:// 开头".into());
        }
        cfg.url = u.to_string();
    }
    if let Some(v) = value.get("username").and_then(|x| x.as_str()) {
        cfg.username = v.trim().to_string();
    }
    if let Some(v) = value.get("remote_path").and_then(|x| x.as_str()) {
        let mut p = v.trim().to_string();
        if p.is_empty() {
            p = default_path();
        }
        if !p.starts_with('/') {
            p = format!("/{p}");
        }
        if !p.ends_with('/') {
            p.push('/');
        }
        cfg.remote_path = p;
    }
    if let Some(v) = value.get("auto_sync").and_then(|x| x.as_bool()) {
        cfg.auto_sync = v;
    }
    if let Some(pw) = value.get("password").and_then(|x| x.as_str()) {
        if !pw.is_empty() {
            secrets::secret_save(data_dir, SYNC_SECRET_KEY, pw.as_bytes())?;
        }
    }
    if value.get("clear_password").and_then(|x| x.as_bool()) == Some(true) {
        secrets::secret_delete(data_dir, SYNC_SECRET_KEY)?;
    }
    if cfg.auto_sync && cfg.url.is_empty() {
        // 允许只保存一部分配置用于编辑界面
    }
    save_config(data_dir, &cfg)?;
    Ok(sync_config_view(data_dir))
}

fn webdav_url(cfg: &SyncConfig, rel: &str) -> String {
    format!(
        "{}/{}",
        cfg.url.trim_end_matches('/'),
        rel.trim_start_matches('/')
    )
}

fn remote_rel(cfg: &SyncConfig, file: &str) -> String {
    let root = cfg.remote_path.trim_matches('/');
    if root.is_empty() {
        file.trim_start_matches('/').to_string()
    } else {
        format!("{}/{}", root, file.trim_start_matches('/'))
    }
}

fn dav_client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .user_agent("FinalReview/2.0 WebDAV")
        .timeout(std::time::Duration::from_secs(40))
        .build()
        .map_err(|e| e.to_string())
}

pub(crate) async fn ensure_remote_dirs(client: &reqwest::Client, cfg: &SyncConfig, password: &str) -> Result<(), String> {
    let root = cfg.remote_path.trim_matches('/');
    if !root.is_empty() {
        let mut acc = String::new();
        for part in root.split('/').filter(|s| !s.is_empty()) {
            acc.push_str(part);
            acc.push('/');
            let rel = acc.trim_end_matches('/').to_string();
            let method = reqwest::Method::from_bytes(b"MKCOL").map_err(|e| e.to_string())?;
            let resp = client
                .request(method, webdav_url(cfg, &rel))
                .basic_auth(&cfg.username, Some(password))
                .send()
                .await
                .map_err(|e| format!("WebDAV 连接失败: {e}"))?;
            let s = resp.status();
            if !(s.is_success() || s.as_u16() == 405 || s.is_redirection() || s.as_u16() == 409) {
                return Err(format!("创建 WebDAV 目录 {rel} 失败: HTTP {s}"));
            }
        }
    }
    for sub in ["files", "files/shuyuan", "files/shuyuan/papers"] {
        let rel = remote_rel(cfg, sub);
        let method = reqwest::Method::from_bytes(b"MKCOL").map_err(|e| e.to_string())?;
        let resp = client
            .request(method, webdav_url(cfg, &rel))
            .basic_auth(&cfg.username, Some(password))
            .send()
            .await
            .map_err(|e| format!("WebDAV 连接失败: {e}"))?;
        let s = resp.status();
        if !(s.is_success() || s.as_u16() == 405 || s.is_redirection() || s.as_u16() == 409) {
            return Err(format!("创建 WebDAV 目录 {rel} 失败: HTTP {s}"));
        }
    }
    Ok(())
}

pub async fn dav_get(
    client: &reqwest::Client,
    cfg: &SyncConfig,
    password: &str,
    file: &str,
) -> Result<Option<Vec<u8>>, String> {
    let rel = remote_rel(cfg, file);
    let resp = client
        .get(webdav_url(cfg, &rel))
        .basic_auth(&cfg.username, Some(password))
        .send()
        .await
        .map_err(|e| format!("WebDAV 下载失败: {e}"))?;
    if resp.status().as_u16() == 404 {
        return Ok(None);
    }
    if !resp.status().is_success() {
        return Err(format!("WebDAV 下载 {file} 失败: HTTP {}", resp.status()));
    }
    Ok(Some(resp.bytes().await.map_err(|e| e.to_string())?.to_vec()))
}

pub async fn dav_put(
    client: &reqwest::Client,
    cfg: &SyncConfig,
    password: &str,
    file: &str,
    bytes: &[u8],
) -> Result<(), String> {
    let rel = remote_rel(cfg, file);
    let resp = client
        .put(webdav_url(cfg, &rel))
        .basic_auth(&cfg.username, Some(password))
        .header("Content-Type", "application/octet-stream")
        .body(bytes.to_vec())
        .send()
        .await
        .map_err(|e| format!("WebDAV 上传失败: {e}"))?;
    if !resp.status().is_success() && resp.status().as_u16() != 204 {
        return Err(format!("WebDAV 上传 {file} 失败: HTTP {}", resp.status()));
    }
    Ok(())
}

pub async fn dav_delete(
    client: &reqwest::Client,
    cfg: &SyncConfig,
    password: &str,
    file: &str,
) -> Result<(), String> {
    let rel = remote_rel(cfg, file);
    let resp = client
        .delete(webdav_url(cfg, &rel))
        .basic_auth(&cfg.username, Some(password))
        .send()
        .await
        .map_err(|e| format!("WebDAV 删除失败: {e}"))?;
    if resp.status().is_success() || resp.status().as_u16() == 404 {
        Ok(())
    } else {
        Err(format!("WebDAV 删除 {file} 失败: HTTP {}", resp.status()))
    }
}

pub fn webdav_password(data_dir: &Path) -> Result<String, String> {
    match secrets::secret_load(data_dir, SYNC_SECRET_KEY)? {
        Some(b) => String::from_utf8(b).map_err(|_| "WebDAV 密码数据损坏".into()),
        None => Ok(String::new()),
    }
}

pub fn update_status(
    data_dir: &Path,
    result: Result<String, String>,
    conflicts: Vec<Value>,
) {
    let mut st = load_state(data_dir);
    match result {
        Ok(summary) => {
            st.last_sync_at = Some(now_iso());
            st.last_error = None;
            st.last_summary = Some(summary);
            st.conflicts = conflicts;
        }
        Err(e) => {
            st.last_error = Some(e);
        }
    }
    let _ = save_state(data_dir, &st);
}
