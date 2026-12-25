use crate::secrets;
use crate::storage::{
    atomic_write_json, copy_dir_missing, find_legacy_shuyuan_dirs, load_meta, now_iso, save_meta,
    shuyuan_dir, AppMeta,
};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

fn find_old_config_dir() -> Option<PathBuf> {
    let home = crate::storage::home_dir()?;
    let p = home.join(".shuyuan-campus");
    if p.is_dir() {
        Some(p)
    } else {
        None
    }
}

/// 首次启动时把旧桌面网页版的本地数据复制进新 App 数据目录；旧目录保持不动。
pub fn run_startup_migration(data_dir: &Path) -> Result<AppMeta, String> {
    let mut meta = load_meta(data_dir);
    if meta.legacy_shuyuan_imported {
        return Ok(meta);
    }
    let Some(src) = find_legacy_shuyuan_dirs().into_iter().next() else {
        return Ok(meta);
    };
    import_shuyuan_from(data_dir, &src, &mut meta)?;
    save_meta(data_dir, &meta)?;
    Ok(meta)
}

fn import_shuyuan_from(
    data_dir: &Path,
    src_data: &Path,
    meta: &mut AppMeta,
) -> Result<u32, String> {
    let dst = shuyuan_dir(data_dir);
    fs::create_dir_all(&dst).map_err(|e| format!("创建数苑数据目录失败: {e}"))?;
    let mut files = 0u32;
    if src_data.join("templates.json").is_file() {
        files += copy_dir_missing(src_data, &dst)?;
    }
    if src_data.join("papers").is_dir() {
        files += copy_dir_missing(&src_data.join("papers"), &dst.join("papers"))?;
    }
    // 旧配置（token/userPost/base/term）复制；若新建配置已存在则不覆盖
    let old_cfg_dir = find_old_config_dir();
    if let Some(cfg_dir) = &old_cfg_dir {
        let from_cfg = cfg_dir.join("config.json");
        let to_cfg = dst.join("config.json");
        if from_cfg.is_file() && !to_cfg.exists() {
            if let Some(parent) = to_cfg.parent() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            fs::copy(&from_cfg, &to_cfg).map_err(|e| format!("复制旧登录配置失败: {e}"))?;
            files += 1;
        }
        let old_creds = cfg_dir.join("credentials.dat");
        if old_creds.is_file() {
            match secrets::migrate_old_credentials(data_dir, &old_creds) {
                Ok(true) => meta.legacy_login_migrated = true,
                _ => {}
            }
        }
    }
    meta.legacy_shuyuan_imported = true;
    meta.legacy_shuyuan_source = Some(src_data.display().to_string());
    meta.legacy_imported_at = Some(now_iso());
    meta.legacy_imported_files = files;
    Ok(files)
}

pub fn import_from_explicit_path(data_dir: &Path, path: &str) -> Result<Value, String> {
    let mut meta = load_meta(data_dir);
    let raw = PathBuf::from(path.trim());
    let src = if raw.join("templates.json").is_file() || raw.join("papers").is_dir() {
        raw
    } else if raw.join("data").is_dir()
        && (raw.join("data").join("templates.json").is_file()
            || raw.join("data").join("papers").is_dir())
    {
        raw.join("data")
    } else {
        return Err("这个目录里没有找到 templates.json 或 papers/，请选旧版数苑的 data 目录或其上级目录".into());
    };
    let files = import_shuyuan_from(data_dir, &src, &mut meta)?;
    save_meta(data_dir, &meta)?;
    // 清掉一次性导入标记以便下次启动仍可看到（不需要：直接返回结果）
    Ok(json!({
        "ok": true,
        "imported": true,
        "source": src.display().to_string(),
        "files": files,
        "loginMigrated": meta.legacy_login_migrated,
    }))
}

pub fn migration_info(data_dir: &Path) -> Value {
    let meta = load_meta(data_dir);
    let candidates: Vec<String> = find_legacy_shuyuan_dirs()
        .into_iter()
        .map(|p| p.display().to_string())
        .collect();
    let old_cfg = find_old_config_dir().map(|p| p.display().to_string());
    json!({
        "meta": meta,
        "legacyCandidates": candidates,
        "oldConfigDir": old_cfg,
    })
}

pub fn remember_imported_marker(data_dir: &Path) -> Result<(), String> {
    let meta = load_meta(data_dir);
    atomic_write_json(&data_dir.join("meta.json"), &serde_json::to_value(meta).unwrap())
}
