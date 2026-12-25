use crate::storage::{atomic_write_bytes, now_iso, now_ms};
use crate::study::StudyState;
use serde_json::{json, Value};
use std::fs;
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use tauri::Manager;

fn allowed_rel(rel: &str) -> bool {
    if rel.contains("..") || rel.starts_with('/') || rel.contains('\\') {
        return false;
    }
    rel == "study.json"
        || rel == "assignments.json"
        || rel == "sync_config.json"
        || rel == "meta.json"
        || rel == "shuyuan/templates.json"
        || rel.starts_with("shuyuan/papers/")
}

fn collect_files(dir: &Path, base: &Path, out: &mut Vec<(String, PathBuf)>) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            collect_files(&p, base, out);
        } else if p.is_file() {
            if let Ok(rel) = p.strip_prefix(base) {
                let rel_s = rel.to_string_lossy().replace('\\', "/");
                if allowed_rel(&rel_s) {
                    out.push((rel_s, p));
                }
            }
        }
    }
}

#[tauri::command(rename_all = "snake_case")]
pub fn data_export_backup(app: tauri::AppHandle, study: tauri::State<'_, StudyState>) -> Result<Value, String> {
    let data_dir = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("无法获取数据目录: {e}"))?;
    // 先把内存里的学习状态落盘
    study.apply_sync(study.export_sync()?)?;
    let export_dir = data_dir.join("exports");
    fs::create_dir_all(&export_dir).map_err(|e| format!("创建导出目录失败: {e}"))?;
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S").to_string();
    let path = export_dir.join(format!("FinalReview-backup-{stamp}.zip"));
    let tmp = export_dir.join(format!("backup-{}.tmp", now_ms()));
    let mut files: Vec<(String, PathBuf)> = Vec::new();
    collect_files(&data_dir, &data_dir, &mut files);
    {
        let file = fs::File::create(&tmp).map_err(|e| format!("创建备份失败: {e}"))?;
        let mut zip = zip::ZipWriter::new(file);
        let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        zip.start_file("backup-info.json", opts).map_err(|e| e.to_string())?;
        zip.write_all(json!({"app":"FinalReview","version":"2.0.1","createdAt":now_iso()}).to_string().as_bytes()).map_err(|e| e.to_string())?;
        for (rel, p) in &files {
            zip.start_file(rel, opts).map_err(|e| e.to_string())?;
            let bytes = fs::read(p).map_err(|e| format!("读取 {rel} 失败: {e}"))?;
            zip.write_all(&bytes).map_err(|e| e.to_string())?;
        }
        zip.finish().map_err(|e| e.to_string())?;
    }
    let bytes = fs::read(&tmp).map_err(|e| e.to_string())?;
    fs::remove_file(&tmp).ok();
    atomic_write_bytes(&path, &bytes)?;
    Ok(json!({
        "ok": true,
        "path": path.display().to_string(),
        "size": bytes.len(),
        "files": files.len(),
        "note": "备份不含账号密码、token、HAR、WebDAV 密码等本机凭据。"
    }))
}

#[tauri::command(rename_all = "snake_case")]
pub fn data_import_backup(app: tauri::AppHandle, study: tauri::State<'_, StudyState>, path: String) -> Result<Value, String> {
    let data_dir = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("无法获取数据目录: {e}"))?;
    let p = PathBuf::from(path.trim());
    if !p.is_file() {
        return Err("备份文件不存在".into());
    }
    let file = fs::File::open(&p).map_err(|e| format!("打开备份失败: {e}"))?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| format!("备份文件不是有效 zip: {e}"))?;
    let mut imported = 0u32;
    for i in 0..zip.len() {
        let mut zf = zip.by_index(i).map_err(|e| e.to_string())?;
        let name = zf.name().replace('\\', "/");
        if name == "backup-info.json" { continue; }
        if !allowed_rel(&name) {
            return Err(format!("备份包含不允许的路径: {name}"));
        }
        let rel_path = Path::new(&name);
        if rel_path.components().any(|c| matches!(c, Component::ParentDir | Component::RootDir | Component::Prefix(_))) {
            return Err(format!("备份路径不安全: {name}"));
        }
        let dest = data_dir.join(&name);
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut buf = Vec::new();
        zf.read_to_end(&mut buf).map_err(|e| e.to_string())?;
        atomic_write_bytes(&dest, &buf)?;
        imported += 1;
    }
    study.reload_from_disk()?;
    Ok(json!({"ok": true, "imported": imported, "message": format!("已恢复 {imported} 个数据文件；数苑内容已生效，账号如需重新登录请按提示操作。")}))
}
