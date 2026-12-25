use base64::Engine;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

const REPO_OWNER: &str = "yuyangu";
const REPO_NAME: &str = "final-review";
const BRANCH: &str = "main";

pub fn app_version() -> String {
    option_env!("FINALREVIEW_VERSION_NAME")
        .unwrap_or(env!("CARGO_PKG_VERSION"))
        .to_string()
}

fn version_parts(v: &str) -> Vec<u64> {
    v.trim_start_matches('v')
        .split(|c: char| c == '.' || c == '-' || c == '+')
        .take_while(|s| !s.is_empty())
        .map(|s| s.parse::<u64>().unwrap_or(0))
        .collect()
}

pub fn is_newer(current: &str, latest: &str) -> bool {
    let a = version_parts(current);
    let b = version_parts(latest);
    for i in 0..a.len().max(b.len()) {
        let x = a.get(i).copied().unwrap_or(0);
        let y = b.get(i).copied().unwrap_or(0);
        if y > x {
            return true;
        }
        if y < x {
            return false;
        }
    }
    false
}

async fn fetch_manifest(client: &reqwest::Client) -> Result<Value, String> {
    let api = format!(
        "https://api.github.com/repos/{REPO_OWNER}/{REPO_NAME}/contents/dist/version.json?ref={BRANCH}"
    );
    let resp = client
        .get(&api)
        .header("Accept", "application/vnd.github.raw")
        .header("User-Agent", "FinalReview")
        .timeout(std::time::Duration::from_secs(20))
        .send()
        .await;
    let text = match resp {
        Ok(r) if r.status().is_success() => r.text().await.map_err(|e| e.to_string())?,
        _ => {
            let raw = format!(
                "https://raw.githubusercontent.com/{REPO_OWNER}/{REPO_NAME}/{BRANCH}/dist/version.json?t={}",
                chrono::Utc::now().timestamp_millis()
            );
            let r = client
                .get(&raw)
                .header("User-Agent", "FinalReview")
                .timeout(std::time::Duration::from_secs(20))
                .send()
                .await
                .map_err(|e| format!("检查更新失败：{e}"))?;
            if !r.status().is_success() {
                return Err(format!("检查更新失败：HTTP {}", r.status()));
            }
            r.text().await.map_err(|e| e.to_string())?
        }
    };
    // 兼容 contents API 返回 base64 JSON 的情况
    if let Ok(v) = serde_json::from_str::<Value>(&text) {
        if let Some(content) = v.get("content").and_then(|x| x.as_str()) {
            if let Ok(bytes) = base64::engine::general_purpose::STANDARD
                .decode(content.replace('\n', ""))
            {
                if let Ok(parsed) = serde_json::from_slice::<Value>(&bytes) {
                    return Ok(parsed);
                }
            }
        }
        if v.get("versionName").is_some() || v.get("android").is_some() {
            return Ok(v);
        }
    }
    Err("更新清单格式不正确".into())
}

#[tauri::command(rename_all = "snake_case")]
pub async fn update_check(current_version: Option<String>) -> Result<Value, String> {
    let client = reqwest::Client::builder()
        .user_agent("FinalReview")
        .build()
        .map_err(|e| e.to_string())?;
    let manifest = fetch_manifest(&client).await?;
    let current = current_version.unwrap_or_else(app_version);
    let latest = manifest
        .get("versionName")
        .and_then(|x| x.as_str())
        .or_else(|| {
            manifest
                .get("windows")
                .and_then(|w| w.get("version"))
                .and_then(|x| x.as_str())
        })
        .unwrap_or("")
        .to_string();
    let windows = manifest.get("windows").cloned().unwrap_or(Value::Null);
    let android = manifest.get("android").cloned().unwrap_or_else(|| {
        if manifest.get("apkUrl").is_some() {
            json!({
                "versionName": manifest.get("versionName").cloned().unwrap_or(Value::Null),
                "versionCode": manifest.get("versionCode").cloned().unwrap_or(Value::Null),
                "apkUrl": manifest.get("apkUrl").cloned().unwrap_or(Value::Null),
                "sha256": manifest.get("sha256").cloned().unwrap_or(Value::Null),
                "note": manifest.get("note").cloned().unwrap_or(Value::Null),
            })
        } else {
            Value::Null
        }
    });
    let has_update = !latest.is_empty() && is_newer(&current, &latest);
    Ok(json!({
        "current": current,
        "latest": latest,
        "hasUpdate": has_update,
        "manifest": manifest,
        "windows": windows,
        "android": android,
        "releaseUrl": format!("https://github.com/{REPO_OWNER}/{REPO_NAME}/releases"),
    }))
}

fn update_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("updates")
}

#[tauri::command(rename_all = "snake_case")]
pub async fn update_download(
    app: tauri::AppHandle,
    url: String,
    file_name: String,
    sha256: Option<String>,
) -> Result<Value, String> {
    use tauri::Manager;
    let data_dir = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("无法获取应用数据目录: {e}"))?;
    let safe_name: String = file_name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || "._-".contains(c) { c } else { '_' })
        .collect();
    if safe_name.trim_matches('_').is_empty() || safe_name.contains("..") {
        return Err("文件名不合法".into());
    }
    let dir = update_dir(&data_dir);
    std::fs::create_dir_all(&dir).map_err(|e| format!("创建下载目录失败: {e}"))?;
    let path = dir.join(&safe_name);
    let client = reqwest::Client::builder()
        .user_agent("FinalReview")
        .timeout(std::time::Duration::from_secs(600))
        .build()
        .map_err(|e| e.to_string())?;
    let r = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("下载失败：{e}"))?;
    if !r.status().is_success() {
        return Err(format!("下载失败：HTTP {}", r.status()));
    }
    let bytes = r.bytes().await.map_err(|e| format!("读取下载内容失败：{e}"))?;
    let mut hasher = Sha256::new();
    hasher.update(&bytes);
    let digest = hex::encode(hasher.finalize());
    if let Some(expected) = sha256.filter(|s| !s.trim().is_empty()) {
        if !expected.eq_ignore_ascii_case(&digest) {
            return Err("下载文件校验失败（SHA-256 不一致）".into());
        }
    }
    crate::storage::atomic_write_bytes(&path, &bytes)?;
    Ok(json!({
        "ok": true,
        "path": path.display().to_string(),
        "size": bytes.len(),
        "sha256": digest,
    }))
}

pub fn open_path_with_system(path: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        let ext = path
            .extension()
            .and_then(|x| x.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if ext == "exe" || ext == "msi" {
            std::process::Command::new("cmd")
                .args(["/C", "start", "", &path.display().to_string()])
                .spawn()
                .map_err(|e| format!("启动安装包失败: {e}"))?;
        } else {
            std::process::Command::new("rundll32")
                .args(["url.dll,FileProtocolHandler", &path.display().to_string()])
                .spawn()
                .map_err(|e| format!("打开文件失败: {e}"))?;
        }
        Ok(())
    }
    #[cfg(target_os = "android")]
    {
        crate::platform::android_open_file(path)
    }
    #[cfg(all(not(windows), not(target_os = "android")))]
    {
        let _ = path;
        Err("当前平台暂不支持自动打开文件".into())
    }
}

#[tauri::command(rename_all = "snake_case")]
pub fn open_external(url: String) -> Result<(), String> {
    // 只允许打开 http/https，避免被当成命令或本地路径
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err("只支持打开 http/https 链接".into());
    }
    #[cfg(windows)]
    {
        std::process::Command::new("rundll32")
            .args(["url.dll,FileProtocolHandler", &url])
            .spawn()
            .map_err(|e| format!("打开链接失败: {e}"))?;
        Ok(())
    }
    #[cfg(target_os = "android")]
    {
        crate::platform::android_open_url(&url)
    }
    #[cfg(all(not(windows), not(target_os = "android")))]
    {
        let _ = url;
        Err("当前平台暂不支持打开外部链接".into())
    }
}

#[tauri::command(rename_all = "snake_case")]
pub fn open_update_installer(path: String) -> Result<(), String> {
    let p = PathBuf::from(&path);
    if !p.is_file() {
        return Err("安装包不存在，请重新下载".into());
    }
    open_path_with_system(&p)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare() {
        assert!(is_newer("2.0.0", "2.0.20261225.1000"));
        assert!(!is_newer("2.0.1", "2.0.0"));
        assert!(!is_newer("2.0.0", "2.0.0"));
        assert!(is_newer("1.9.9", "2.0.0"));
    }
}
