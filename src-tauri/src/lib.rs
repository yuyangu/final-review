mod assign_online;
mod assign_parse;
mod assignments;
mod online_login;
mod backup;
mod migration;
mod platform;
mod secrets;
mod storage;
mod sync;
mod sync_engine;
mod shuyuan;
#[path = "study_impl.rs"]
mod study;
mod update;

use serde_json::{json, Value};
use std::path::PathBuf;
use tauri::{Manager, State};

#[cfg(desktop)]
fn theme_window_color(theme: tauri::utils::Theme) -> tauri::window::Color {
    match theme {
        tauri::utils::Theme::Dark => tauri::window::Color(11, 17, 28, 255),
        _ => tauri::window::Color(243, 246, 251, 255),
    }
}

#[cfg(desktop)]
fn sync_window_background(app: &tauri::AppHandle, label: &str) {
    if let Some(window) = app.get_webview_window(label) {
        if let Ok(theme) = window.theme() {
            let _ = window.set_background_color(Some(theme_window_color(theme)));
        }
    }
}

fn data_dir_of(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("无法获取应用数据目录: {e}"))?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("创建应用数据目录失败: {e}"))?;
    Ok(dir)
}

#[tauri::command(rename_all = "snake_case")]
fn app_info(app: tauri::AppHandle) -> Result<Value, String> {
    let data_dir = data_dir_of(&app)?;
    let platform = if cfg!(target_os = "android") {
        "android"
    } else if cfg!(windows) {
        "windows"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else {
        "linux"
    };
    Ok(json!({
        "name": "FinalReview",
        "version": update::app_version(),
        "versionCode": 2026122504,
        "platform": platform,
        "dataDir": data_dir.display().to_string(),
        "migration": migration::migration_info(&data_dir),
        "sync": sync::sync_config_view(&data_dir),
    }))
}

#[tauri::command(rename_all = "snake_case")]
fn app_migration_info(app: tauri::AppHandle) -> Result<Value, String> {
    Ok(migration::migration_info(&data_dir_of(&app)?))
}

#[tauri::command(rename_all = "snake_case")]
fn app_import_legacy_shuyuan(app: tauri::AppHandle, path: String) -> Result<Value, String> {
    let data_dir = data_dir_of(&app)?;
    let mut result = migration::import_from_explicit_path(&data_dir, &path)?;
    if let Some(obj) = result.as_object_mut() {
        obj.insert("restartRequired".into(), Value::Bool(true));
    }
    Ok(result)
}

#[tauri::command(rename_all = "snake_case")]
fn sync_get_config(app: tauri::AppHandle) -> Result<Value, String> {
    Ok(sync::sync_config_view(&data_dir_of(&app)?))
}

#[tauri::command(rename_all = "snake_case")]
fn sync_save_config(app: tauri::AppHandle, config: Value) -> Result<Value, String> {
    sync::save_config_from_value(&data_dir_of(&app)?, &config)
}

#[tauri::command(rename_all = "snake_case")]
fn sync_status(app: tauri::AppHandle) -> Result<Value, String> {
    let data_dir = data_dir_of(&app)?;
    let st = sync::load_state(&data_dir);
    Ok(json!({ "ok": true, "status": st }))
}

#[tauri::command(rename_all = "snake_case")]
async fn sync_now(
    app: tauri::AppHandle,
    study: State<'_, study::StudyState>,
) -> Result<Value, String> {
    let data_dir = data_dir_of(&app)?;
    sync_engine::sync_now(&study, &data_dir).await
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(online_login::OnlineLoginState::default())
        .setup(|app| {
            #[cfg(desktop)]
            sync_window_background(app.handle(), "main");
            if let Ok(dir) = data_dir_of(app.handle()) {
                if let Err(e) = migration::run_startup_migration(&dir) {
                    eprintln!("旧数苑数据迁移失败: {e}");
                }
                let study_state = study::StudyState::new(&dir)
                    .map_err(|e| -> Box<dyn std::error::Error> { e.into() })?;
                app.manage(study_state);
                let shuyuan_state = shuyuan::ShuyuanState::new(&dir)
                    .map_err(|e| -> Box<dyn std::error::Error> { e.into() })?;
                app.manage(shuyuan_state);
                let assignments_state = assignments::AssignmentsState::new(&dir)
                    .map_err(|e| -> Box<dyn std::error::Error> { e.into() })?;
                app.manage(assignments_state);
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            #[cfg(desktop)]
            if matches!(event, tauri::WindowEvent::ThemeChanged(_)) {
                sync_window_background(window.app_handle(), window.label());
            }
        })
        .invoke_handler(tauri::generate_handler![
            app_info,
            app_migration_info,
            app_import_legacy_shuyuan,
            sync_get_config,
            sync_save_config,
            sync_status,
            sync_now,
            update::update_check,
            update::update_download,
            update::open_external,
            update::open_update_installer,
            study::study_bootstrap,
            study::study_answer,
            study::study_wrongbook,
            study::study_review_wrong,
            study::study_mark_mastered,
            study::study_mark_wrong_mastered,
            study::study_card_review,
            study::study_update_settings,
            study::study_add_to_wrongbook,
            study::study_add_snapshot,
            shuyuan::shuyuan_bootstrap,
            shuyuan::shuyuan_login,
            shuyuan::shuyuan_logout,
            shuyuan::shuyuan_set_token,
            shuyuan::shuyuan_import_har_text,
            shuyuan::shuyuan_import_har_path,
            shuyuan::shuyuan_set_demo,
            shuyuan::shuyuan_auth_info,
            shuyuan::shuyuan_courses,
            shuyuan::shuyuan_templates,
            shuyuan::shuyuan_create_template,
            shuyuan::shuyuan_update_template,
            shuyuan::shuyuan_delete_template,
            shuyuan::shuyuan_duplicate_template,
            shuyuan::shuyuan_points,
            shuyuan::shuyuan_types,
            shuyuan::shuyuan_papers,
            shuyuan::shuyuan_paper,
            shuyuan::shuyuan_build_paper,
            shuyuan::shuyuan_save_draft,
            shuyuan::shuyuan_submit_paper,
            shuyuan::shuyuan_add_image,
            shuyuan::shuyuan_remove_image,
            shuyuan::shuyuan_image_data,
            shuyuan::shuyuan_records,
            shuyuan::shuyuan_record_detail,
            backup::data_export_backup,
            backup::data_import_backup,
            assignments::assignment_bootstrap,
            assignments::assignment_parse_local,
            assignments::assignment_parse_upload,
            assignments::assignment_parse_text,
            assignments::assignment_fetch_online,
            online_login::online_login_password,
            online_login::online_qrcode_start,
            online_login::online_qrcode_poll,
            online_login::online_login_cookie,
            assignments::assignment_save,
            assignments::assignment_delete,
            assignments::assignment_answer,
            assignments::assignment_self,
            assignments::assignment_reset,
        ])
        .run(tauri::generate_context!())
        .expect("error while running FinalReview");
}
