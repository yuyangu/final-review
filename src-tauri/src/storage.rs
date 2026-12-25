use serde_json::Value;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn now_iso() -> String {
    chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string()
}

pub fn atomic_write_bytes(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("创建目录失败: {e}"))?;
    }
    let tmp = path.with_extension(format!(
        "{}.{}.tmp",
        path.extension().and_then(|s| s.to_str()).unwrap_or("dat"),
        std::process::id()
    ));
    {
        let mut f = fs::File::create(&tmp).map_err(|e| format!("写临时文件失败: {e}"))?;
        f.write_all(bytes).map_err(|e| format!("写入失败: {e}"))?;
        f.sync_all().map_err(|e| format!("落盘失败: {e}"))?;
    }
    fs::rename(&tmp, path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("替换文件失败: {e}")
    })
}

pub fn atomic_write_json(path: &Path, value: &Value) -> Result<(), String> {
    let text = serde_json::to_string_pretty(value).map_err(|e| format!("序列化失败: {e}"))?;
    atomic_write_bytes(path, text.as_bytes())
}

pub fn read_json(path: &Path) -> Option<Value> {
    let text = fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

pub fn copy_dir_missing(src: &Path, dst: &Path) -> Result<u32, String> {
    let mut copied = 0u32;
    if !src.is_dir() {
        return Ok(0);
    }
    fs::create_dir_all(dst).map_err(|e| format!("创建目录失败: {e}"))?;
    for entry in fs::read_dir(src).map_err(|e| format!("读取目录失败: {e}"))? {
        let entry = entry.map_err(|e| format!("读取目录项失败: {e}"))?;
        let from = entry.path();
        let to = dst.join(entry.file_name());
        if from.is_dir() {
            copied += copy_dir_missing(&from, &to)?;
        } else if !to.exists() {
            if let Some(parent) = to.parent() {
                fs::create_dir_all(parent).map_err(|e| format!("创建目录失败: {e}"))?;
            }
            fs::copy(&from, &to).map_err(|e| format!("复制 {} 失败: {e}", from.display()))?;
            copied += 1;
        }
    }
    Ok(copied)
}

pub fn copy_dir_overwrite(src: &Path, dst: &Path) -> Result<u32, String> {
    let mut copied = 0u32;
    if !src.is_dir() {
        return Ok(0);
    }
    fs::create_dir_all(dst).map_err(|e| format!("创建目录失败: {e}"))?;
    for entry in fs::read_dir(src).map_err(|e| format!("读取目录失败: {e}"))? {
        let entry = entry.map_err(|e| format!("读取目录项失败: {e}"))?;
        let from = entry.path();
        let to = dst.join(entry.file_name());
        if from.is_dir() {
            copied += copy_dir_overwrite(&from, &to)?;
        } else {
            if let Some(parent) = to.parent() {
                fs::create_dir_all(parent).map_err(|e| format!("创建目录失败: {e}"))?;
            }
            fs::copy(&from, &to).map_err(|e| format!("复制 {} 失败: {e}", from.display()))?;
            copied += 1;
        }
    }
    Ok(copied)
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct AppMeta {
    #[serde(default = "default_schema")]
    pub schema_version: u32,
    #[serde(default)]
    pub legacy_shuyuan_imported: bool,
    #[serde(default)]
    pub legacy_shuyuan_source: Option<String>,
    #[serde(default)]
    pub legacy_imported_at: Option<String>,
    #[serde(default)]
    pub legacy_imported_files: u32,
    #[serde(default)]
    pub legacy_login_migrated: bool,
}

fn default_schema() -> u32 {
    2
}

impl Default for AppMeta {
    fn default() -> Self {
        Self {
            schema_version: 2,
            legacy_shuyuan_imported: false,
            legacy_shuyuan_source: None,
            legacy_imported_at: None,
            legacy_imported_files: 0,
            legacy_login_migrated: false,
        }
    }
}

pub fn meta_path(data_dir: &Path) -> PathBuf {
    data_dir.join("meta.json")
}

pub fn load_meta(data_dir: &Path) -> AppMeta {
    read_json(&meta_path(data_dir))
        .and_then(|v| serde_json::from_value(v).ok())
        .unwrap_or_default()
}

pub fn save_meta(data_dir: &Path, meta: &AppMeta) -> Result<(), String> {
    let v = serde_json::to_value(meta).map_err(|e| e.to_string())?;
    atomic_write_json(&meta_path(data_dir), &v)
}

pub fn shuyuan_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("shuyuan")
}

pub fn home_dir() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
}

/// 找出旧版桌面「数苑自主训练」的 data 目录；只返回确实存在的目录。
pub fn find_legacy_shuyuan_dirs() -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut push = |p: PathBuf| {
        if p.join("templates.json").is_file() || p.join("papers").is_dir() {
            if !out.iter().any(|x| x == &p) {
                out.push(p);
            }
        }
    };
    for key in ["FINALREVIEW_LEGACY_SHUIYUAN_DATA", "SHUYUAN_SELFTRAINING_DATA"] {
        if let Some(p) = std::env::var_os(key) {
            push(PathBuf::from(p));
        }
    }
    // 旧目录通常与当前应用目录相邻：final-review/../shuyuan-selftraining/data
    if let Ok(exe) = std::env::current_exe() {
        let mut cur = exe.parent();
        for _ in 0..6 {
            if let Some(dir) = cur {
                push(dir.join("shuyuan-selftraining").join("data"));
                push(dir.join("legacy-shuyuan").join("data"));
                cur = dir.parent();
            }
        }
    }
    if let Some(home) = home_dir() {
        push(home.join("shuyuan-selftraining").join("data"));
        push(home.join("Documents").join("shuyuan-selftraining").join("data"));
        push(home.join("Desktop").join("shuyuan-selftraining").join("data"));
        push(
            PathBuf::from(
                "D:/WORKSPACE/WorkBuddy/2026-09-25-14-38-26/android/shuyuan-selftraining/data",
            ),
        );
    }
    out
}
