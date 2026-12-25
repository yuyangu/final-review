//! 数苑 · 自主训练：State 业务逻辑与 Tauri 命令。
//!
//! 数据放在 `<app_data_dir>/shuyuan/`：templates.json、papers/<logId>.json、
//! papers/<logId>/images/<imageId>.<ext>、config.json。
//! 账号密码只通过 `crate::secrets`（key=`shuyuan_credentials`）保存。

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use base64::Engine;
use serde_json::{json, Map, Value};
use tauri::State;

#[path = "shuyuan_api.rs"]
pub mod shuyuan_api;
use shuyuan_api as api;

const CREDENTIAL_KEY: &str = "shuyuan_credentials";
const IMG_MAX_BYTES: usize = 8 * 1024 * 1024;
const IMG_PER_QUESTION: usize = 6;

const DEMO_QUESTION_TAGS: &[(&str, &[(i64, i64, i64)])] = &[
    (
        "demo-pool-a",
        &[
            (5, 2, 1),
            (5, 2, 3),
            (5, 2, 5),
            (5, 3, 1),
            (5, 3, 5),
            (5, 1, 1),
            (5, 1, 5),
        ],
    ),
    (
        "demo-pool-b",
        &[
            (1, 1, 1),
            (1, 2, 1),
            (1, 3, 1),
            (2, 1, 1),
            (2, 2, 1),
            (2, 3, 1),
            (4, 1, 1),
            (4, 2, 1),
            (4, 3, 1),
        ],
    ),
];

static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone)]
pub struct AppError {
    pub message: String,
    pub status: u16,
    pub code: i64,
}

impl AppError {
    fn new(message: impl Into<String>, status: u16) -> Self {
        Self {
            message: message.into(),
            status,
            code: status as i64,
        }
    }

    fn with_code(mut self, code: i64) -> Self {
        self.code = code;
        self
    }
}

impl From<AppError> for String {
    fn from(e: AppError) -> Self {
        if e.code != 0 && e.code != 400 && e.code != e.status as i64 {
            format!("{}（错误码 {}）", e.message, e.code)
        } else if e.code == 404 {
            format!("{}（错误码 404）", e.message)
        } else {
            e.message
        }
    }
}

fn api_app_error(e: api::ApiError, status: u16) -> AppError {
    AppError {
        message: e.message,
        status,
        code: e.code,
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn now_secs_f64() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

fn now_iso() -> String {
    chrono::Local::now()
        .format("%Y-%m-%dT%H:%M:%S%:z")
        .to_string()
}

// ---------------------------------------------------------------------------
// 文件读写
// ---------------------------------------------------------------------------

fn read_json_value(path: &Path) -> Option<Value> {
    let text = fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

fn atomic_write_bytes(path: &Path, bytes: &[u8]) -> Result<(), AppError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| AppError::new(format!("创建目录失败: {e}"), 500))?;
    }
    let name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("data");
    let seq = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let tmp = path.with_file_name(format!(".{name}.{}.{seq}.tmp", std::process::id()));
    let write_res = (|| -> std::io::Result<()> {
        let mut f = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        Ok(())
    })();
    if let Err(e) = write_res {
        let _ = fs::remove_file(&tmp);
        return Err(AppError::new(format!("写临时文件失败: {e}"), 500));
    }
    if let Err(e) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(AppError::new(format!("替换文件失败: {e}"), 500));
    }
    Ok(())
}

fn write_json_atomic(path: &Path, value: &Value) -> Result<(), AppError> {
    let text = serde_json::to_string(value)
        .map_err(|e| AppError::new(format!("序列化失败: {e}"), 500))?;
    atomic_write_bytes(path, text.as_bytes())
}

fn demo_fixture() -> Value {
    serde_json::from_str::<Value>(include_str!("../resources/demo.json"))
        .unwrap_or_else(|_| json!({}))
}

fn demo_templates() -> Vec<Value> {
    let v: Value = serde_json::from_str(include_str!("../resources/demo_templates.json"))
        .unwrap_or_else(|_| json!({"templates": []}));
    v.get("templates").and_then(Value::as_array).cloned().unwrap_or_default()
}

fn safe_path_component(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 160
        && s != "."
        && s != ".."
        && !s.contains("..")
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '.')
}

fn must_log_id(v: &Value) -> Result<String, AppError> {
    let s = id_string(v);
    let s = s.trim();
    if !safe_path_component(s) {
        return Err(AppError::new(format!("logId 不合法：{s}"), 400));
    }
    Ok(s.to_string())
}

fn id_string(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        _ => api::json_text(v),
    }
}

fn text_or(v: Option<&Value>, default: &str) -> String {
    match v {
        Some(x) if api::truthy(x) => api::json_text(x),
        _ => default.to_string(),
    }
}

fn int_or(v: Option<&Value>, default: i64) -> i64 {
    v.and_then(api::int_of).unwrap_or(default)
}

fn num_or(v: Option<&Value>, default: f64) -> f64 {
    match v {
        Some(Value::Number(n)) => n.as_f64().unwrap_or(default),
        Some(Value::String(s)) => {
            let t = s.trim();
            if t.is_empty() {
                default
            } else {
                t.parse::<f64>().unwrap_or(default)
            }
        }
        Some(Value::Bool(b)) => {
            if *b {
                1.0
            } else {
                0.0
            }
        }
        _ => default,
    }
}

fn char_len(s: &str) -> usize {
    s.chars().count()
}

fn truncate_chars(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        s.chars().take(n).collect()
    }
}

fn plain_html(s: &str) -> String {
    api::html_to_text(s)
}

fn maybe_html(v: Option<&Value>) -> String {
    let s = match v {
        None => String::new(),
        Some(Value::Null) => String::new(),
        Some(x) => api::json_text(x),
    };
    if s.contains('<') && s.contains('>') {
        plain_html(&s)
    } else {
        s.trim().to_string()
    }
}

fn pick_truthy<'a>(vals: &[Option<&'a Value>]) -> Option<&'a Value> {
    vals.iter()
        .find_map(|v| *v)
        .filter(|v| api::truthy(v))
}

// ---------------------------------------------------------------------------
// 考点规则校验 / 题目视图
// ---------------------------------------------------------------------------

fn clean_item(it: &Value, i: usize) -> Result<Value, AppError> {
    let Some(obj) = it.as_object() else {
        return Err(AppError::new(
            format!("第 {} 条考点规则不是对象", i + 1),
            400,
        ));
    };
    let qn = if obj.get("questionNum").map(api::truthy).unwrap_or(false) {
        int_or(obj.get("questionNum"), 0)
    } else {
        1
    };
    let score = if obj.get("score").map(api::truthy).unwrap_or(false) {
        int_or(obj.get("score"), 0)
    } else {
        1
    };
    let kid = int_or(obj.get("knowledgeId"), 0);
    let tt = int_or(obj.get("titleTypeId"), 0);
    let lv = int_or(obj.get("levelId"), 0);
    if kid <= 0 || tt <= 0 || lv <= 0 {
        return Err(AppError::new(
            format!("第 {} 条考点规则缺少知识点/题型/难度", i + 1),
            400,
        ));
    }
    if qn < 1 || qn > 200 {
        return Err(AppError::new(
            format!("第 {} 条题数应在 1–200 之间", i + 1),
            400,
        ));
    }
    if score < 1 || score > 100 {
        return Err(AppError::new(
            format!("第 {} 条每题分值应在 1–100 之间", i + 1),
            400,
        ));
    }
    Ok(json!({
        "knowledgeId": kid,
        "knowledgeName": text_or(obj.get("knowledgeName"), "").trim(),
        "titleTypeId": tt,
        "titleTypeName": text_or(obj.get("titleTypeName"), "").trim(),
        "levelId": lv,
        "levelName": text_or(obj.get("levelName"), "").trim(),
        "questionNum": qn,
        "score": score,
    }))
}

/// 校验并规整模板；`old` 是编辑前的原模板（保留 id/createdAt）。
fn clean_template(payload: &Value, old: Option<&Value>) -> Result<Value, AppError> {
    if !payload.is_object() {
        return Err(AppError::new("模板数据格式不对", 400));
    }
    let name = text_or(payload.get("name"), "").trim().to_string();
    if name.is_empty() {
        return Err(AppError::new("请给考点模板起个名字", 400));
    }
    if char_len(&name) > 60 {
        return Err(AppError::new("模板名字不能超过 60 个字", 400));
    }
    let note = text_or(payload.get("note"), "").trim().to_string();
    if char_len(&note) > 300 {
        return Err(AppError::new("备注不能超过 300 个字", 400));
    }
    let course_val = payload
        .get("courseId")
        .filter(|v| api::truthy(v))
        .or_else(|| old.and_then(|o| o.get("courseId")))
        .cloned()
        .unwrap_or(Value::Null);
    let course_id = int_or(Some(&course_val), 0);
    if course_id <= 0 {
        return Err(AppError::new("请选择课程", 400));
    }
    let raw_items = payload.get("items").cloned().unwrap_or_else(|| json!([]));
    let Some(items_arr) = raw_items.as_array() else {
        return Err(AppError::new(
            "至少添加一条考点规则（考点 + 题型 + 难度 + 题数）",
            400,
        ));
    };
    if items_arr.is_empty() {
        return Err(AppError::new(
            "至少添加一条考点规则（考点 + 题型 + 难度 + 题数）",
            400,
        ));
    }
    if items_arr.len() > 120 {
        return Err(AppError::new("一条模板最多 120 条考点规则", 400));
    }
    let mut items = Vec::with_capacity(items_arr.len());
    for (i, it) in items_arr.iter().enumerate() {
        items.push(clean_item(it, i)?);
    }
    let course_name_val = payload
        .get("courseName")
        .filter(|v| api::truthy(v))
        .or_else(|| old.and_then(|o| o.get("courseName")))
        .cloned()
        .unwrap_or(Value::Null);
    let course_name = text_or(Some(&course_name_val), "").trim().to_string();
    let old_id = old
        .and_then(|o| o.get("id"))
        .filter(|v| api::truthy(v))
        .map(api::json_text);
    let payload_id = payload
        .get("id")
        .filter(|v| api::truthy(v))
        .map(api::json_text);
    let id = old_id
        .or(payload_id)
        .unwrap_or_else(|| format!("tpl-{}", now_ms()));
    let created_at = old
        .and_then(|o| o.get("createdAt"))
        .filter(|v| api::truthy(v))
        .map(api::json_text)
        .unwrap_or_else(now_iso);
    let last_used_at = old
        .and_then(|o| o.get("lastUsedAt"))
        .cloned()
        .unwrap_or(Value::Null);
    Ok(json!({
        "id": id,
        "name": name,
        "note": note,
        "courseId": course_id,
        "courseName": course_name,
        "items": items,
        "createdAt": created_at,
        "updatedAt": now_iso(),
        "lastUsedAt": last_used_at,
    }))
}

fn is_single_type(t: &Value) -> bool {
    int_or(t.get("titleTypeId"), 0) == 1
        || t.get("options")
            .and_then(Value::as_array)
            .map(|a| !a.is_empty())
            .unwrap_or(false)
}

fn normalize_question(t: &Value, idx: usize) -> Value {
    let mut opts: Vec<Value> = Vec::new();
    if let Some(raw_opts) = t.get("options").and_then(Value::as_array) {
        for o in raw_opts {
            if !o.is_object() {
                continue;
            }
            opts.push(json!({
                "key": text_or(o.get("displayValue"), ""),
                "text": plain_html(&text_or(o.get("text"), "")),
                "itemIndex": text_or(o.get("itemIndex"), ""),
            }));
        }
    }
    opts.sort_by(|a, b| {
        let ka = a.get("key").and_then(Value::as_str).unwrap_or("");
        let kb = b.get("key").and_then(Value::as_str).unwrap_or("");
        ka.cmp(kb)
    });
    let number = {
        let nv = t.get("titleNumber").filter(|v| api::truthy(v));
        text_or(nv, &(idx + 1).to_string()).trim().to_string()
    };
    let single = is_single_type(t);
    let mut type_name = text_or(t.get("questionTypeName"), "").trim().to_string();
    if type_name.is_empty() {
        type_name = if single { "单选题" } else { "主观题" }.to_string();
    }
    json!({
        "idx": idx,
        "number": number,
        "type": if single { "single" } else { "text" },
        "typeName": type_name,
        "score": num_or(t.get("titleScroe"), 1.0),
        "stem": plain_html(&text_or(t.get("title"), "")),
        "options": opts,
        "titleInforId": text_or(t.get("titleInforId"), ""),
        "modelId": text_or(t.get("modelId"), ""),
        "choicesSort": t.get("choicesSort").cloned().unwrap_or(Value::Null),
    })
}

fn normalize_detail(
    t: &Value,
    idx: usize,
    score_map: Option<&HashMap<String, Value>>,
) -> Value {
    let mut q = normalize_question(t, idx);
    let info_id = text_or(t.get("titleInforId"), "");
    let mut got = score_map.and_then(|m| m.get(&info_id)).cloned();
    if got.as_ref().map(|v| v.is_null()).unwrap_or(true) {
        got = t.get("userTitleScore").cloned();
    }
    let ua = pick_truthy(&[t.get("userAnswerAlias"), t.get("userAnswer")]);
    let ans = pick_truthy(&[t.get("answerAlias"), t.get("answer")]);
    let user_answer = maybe_html(ua);
    let answer = maybe_html(ans);
    let analysis = plain_html(&text_or(t.get("answerAnalysis"), ""));
    let corrected = text_or(t.get("isCorrected"), "").to_lowercase() == "true";
    let got_val = match got {
        None | Some(Value::Null) => Value::Null,
        Some(v) => json!(num_or(Some(&v), 0.0)),
    };
    if let Some(o) = q.as_object_mut() {
        o.insert("userAnswer".into(), Value::String(user_answer));
        o.insert("answer".into(), Value::String(answer));
        o.insert("analysis".into(), Value::String(analysis));
        o.insert("isCorrected".into(), Value::Bool(corrected));
        o.insert("got".into(), got_val);
    }
    q
}

fn resolve_answer(t: &Value, raw: Option<&Value>) -> Result<String, AppError> {
    let raw_str = match raw {
        None | Some(Value::Null) => String::new(),
        Some(v) => {
            if api::truthy(v) {
                api::json_text(v)
            } else {
                String::new()
            }
        }
    };
    let raw_str = raw_str.trim();
    if raw_str.is_empty() {
        return Ok(String::new());
    }
    if int_or(t.get("titleTypeId"), 0) != 1 {
        return Ok(raw_str.to_string());
    }
    let mut map: HashMap<String, String> = HashMap::new();
    if let Some(opts) = t.get("options").and_then(Value::as_array) {
        for o in opts {
            if let Some(dv) = o.get("displayValue").filter(|v| !v.is_null()) {
                let key = text_or(Some(dv), "").trim().to_uppercase();
                let idx = text_or(o.get("itemIndex"), "");
                map.insert(key, idx);
            }
        }
    }
    let mut out: Vec<String> = Vec::new();
    for tk in raw_str
        .split(|c| c == ',' || c == '|' || c == '/')
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        if tk.chars().all(|c| c.is_ascii_digit()) {
            out.push(tk.to_string());
            continue;
        }
        let upper = tk.to_uppercase();
        if let Some(idx) = map.get(&upper) {
            out.push(idx.clone());
        } else {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            let choices = keys
                .iter()
                .map(|s| s.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            return Err(AppError::new(
                format!(
                    "题 {} 的选项 {} 不在选项里（可选：{}）",
                    text_or(t.get("titleNumber"), "None"),
                    tk,
                    choices
                ),
                400,
            ));
        }
    }
    Ok(out.join(","))
}

fn clean_images(raw: Option<&Value>) -> Map<String, Value> {
    let mut out = Map::new();
    let Some(obj) = raw.and_then(Value::as_object) else {
        return out;
    };
    for (k, arr_val) in obj {
        let Some(arr) = arr_val.as_array() else {
            continue;
        };
        let mut vals: Vec<Value> = Vec::new();
        for x in arr.iter().take(IMG_PER_QUESTION) {
            let Some(xo) = x.as_object() else {
                continue;
            };
            let idv = xo.get("id").filter(|v| api::truthy(v));
            let Some(idv) = idv else {
                continue;
            };
            let name_raw = text_or(xo.get("name"), "");
            let name = if name_raw.is_empty() {
                "作答图片".to_string()
            } else {
                truncate_chars(&name_raw, 80)
            };
            let mime = text_or(xo.get("mime"), "image/png");
            let size = int_or(xo.get("size"), 0);
            let created = match xo.get("createdAt") {
                Some(v) if api::truthy(v) => v.clone(),
                _ => Value::String(String::new()),
            };
            vals.push(json!({
                "id": id_string(idv),
                "name": name,
                "mime": mime,
                "size": size,
                "createdAt": created,
            }));
        }
        if !vals.is_empty() {
            let key = int_or(Some(&Value::String(k.clone())), 0).to_string();
            out.insert(key, Value::Array(vals));
        }
    }
    out
}

// ---------------------------------------------------------------------------
// State
// ---------------------------------------------------------------------------

struct Session {
    token: String,
    base: String,
    term_id: Option<i64>,
    login_post: String,
    login_user: String,
    demo: bool,
    demo_templates: Vec<Value>,
    demo_papers: HashMap<String, Value>,
    demo_seq: u64,
}

struct Inner {
    app_data_dir: PathBuf,
    root: PathBuf,
    templates_path: PathBuf,
    papers_dir: PathBuf,
    config_path: PathBuf,
    http: reqwest::Client,
    session: Mutex<Session>,
    config_lock: Mutex<()>,
    refresh_lock: tokio::sync::Mutex<()>,
}

#[derive(Clone)]
pub struct ShuyuanState {
    inner: Arc<Inner>,
}

#[derive(Clone)]
struct Credentials {
    user_name: String,
    password: String,
}

impl Inner {
    fn session(&self) -> MutexGuard<'_, Session> {
        self.session
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn read_config(&self) -> Map<String, Value> {
        read_json_value(&self.config_path)
            .and_then(|v| v.as_object().cloned())
            .unwrap_or_default()
    }

    fn update_config<F: FnOnce(&mut Map<String, Value>)>(&self, f: F) -> Result<(), AppError> {
        let _guard = self
            .config_lock
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut cfg = self.read_config();
        f(&mut cfg);
        write_json_atomic(&self.config_path, &Value::Object(cfg))
    }

    fn persist_token(&self, token: &str, base: &str, term: Option<i64>) -> Result<(), AppError> {
        self.update_config(|cfg| {
            cfg.insert("token".into(), Value::String(token.to_string()));
            cfg.insert("base".into(), Value::String(base.to_string()));
            if let Some(t) = term.filter(|t| *t != 0) {
                cfg.insert("term".into(), json!(t));
            }
        })
    }

    fn remember_login_post(&self, user_post: &str, user_name: &str) -> Result<(), AppError> {
        let post = user_post.trim().to_string();
        if post.is_empty() {
            return Ok(());
        }
        let mut s = self.session();
        s.login_post = post;
        let user = if !user_name.trim().is_empty() {
            user_name.trim().to_string()
        } else {
            s.login_user.clone()
        };
        s.login_user = user;
        let post_now = s.login_post.clone();
        let user_now = s.login_user.clone();
        drop(s);
        self.update_config(|cfg| {
            cfg.insert("loginPost".into(), Value::String(post_now));
            cfg.insert("loginUser".into(), Value::String(user_now));
        })
    }

    async fn refresh_token(&self, failed_token: String) -> Option<String> {
        let _refresh_guard = self.refresh_lock.lock().await;
        let (current, base, term, login_post) = {
            let s = self.session();
            (
                s.token.clone(),
                s.base.clone(),
                s.term_id,
                s.login_post.clone(),
            )
        };
        if !failed_token.is_empty() && !current.is_empty() && current != failed_token {
            return Some(current);
        }
        let creds = load_credentials_from(&self.app_data_dir);
        if creds.is_none() && login_post.is_empty() {
            return None;
        }
        let mut new_token = String::new();
        if let Some(c) = &creds {
            if !c.password.is_empty() {
                if let Ok(data) = api::login_with_password(
                    &self.http,
                    &base,
                    &c.user_name,
                    &c.password,
                    Duration::from_secs(20),
                    None,
                )
                .await
                {
                    new_token = data
                        .get("token")
                        .filter(|v| api::truthy(v))
                        .map(|v| api::json_text(v).trim().to_string())
                        .unwrap_or_default();
                }
            }
        }
        if new_token.is_empty() && !login_post.is_empty() {
            match api::login_with_user_post(
                &self.http,
                &base,
                &login_post,
                Duration::from_secs(20),
                None,
            )
            .await
            {
                Ok(data) => {
                    new_token = data
                        .get("token")
                        .filter(|v| api::truthy(v))
                        .map(|v| api::json_text(v).trim().to_string())
                        .unwrap_or_default();
                }
                Err(_) => return None,
            }
        }
        if new_token.is_empty() {
            return None;
        }
        {
            let mut s = self.session();
            s.token = new_token.clone();
        }
        let _ = self.persist_token(&new_token, &base, term);
        Some(new_token)
    }
}

fn load_credentials_from(app_data_dir: &Path) -> Option<Credentials> {
    let bytes = crate::secrets::secret_load(app_data_dir, CREDENTIAL_KEY)
        .ok()
        .flatten()?;
    let v: Value = serde_json::from_slice(&bytes).ok()?;
    let user = v
        .get("userName")
        .or_else(|| v.get("username"))
        .filter(|x| api::truthy(x))
        .map(api::json_text)
        .unwrap_or_default();
    let pass = v
        .get("password")
        .filter(|x| api::truthy(x))
        .map(api::json_text)
        .unwrap_or_default();
    if user.is_empty() || pass.is_empty() {
        None
    } else {
        Some(Credentials {
            user_name: user,
            password: pass,
        })
    }
}

impl ShuyuanState {
    /// 以 App 数据根目录初始化；所有数苑文件落在 `<data_dir>/shuyuan/`。
    pub fn new(data_dir: &Path) -> Result<Self, String> {
        let app_data_dir = data_dir.to_path_buf();
        let root = app_data_dir.join("shuyuan");
        let papers_dir = root.join("papers");
        fs::create_dir_all(&papers_dir).map_err(|e| format!("创建数苑数据目录失败: {e}"))?;
        let root = fs::canonicalize(&root).unwrap_or(root);
        let papers_dir = root.join("papers");
        let templates_path = root.join("templates.json");
        let config_path = root.join("config.json");
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(25))
            .build()
            .map_err(|e| format!("初始化网络客户端失败: {e}"))?;

        let cfg = read_json_value(&config_path)
            .and_then(|v| v.as_object().cloned())
            .unwrap_or_default();
        let token = cfg
            .get("token")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        let base = cfg
            .get("base")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(api::DEFAULT_BASE)
            .trim_end_matches('/')
            .to_string();
        let term = cfg
            .get("term")
            .filter(|v| api::truthy(v))
            .or_else(|| cfg.get("termId"))
            .and_then(api::int_of)
            .filter(|n| *n != 0);
        let login_post = cfg
            .get("loginPost")
            .or_else(|| cfg.get("userPost"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        let login_user = cfg
            .get("loginUser")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string();

        let inner = Arc::new(Inner {
            app_data_dir,
            root,
            templates_path,
            papers_dir,
            config_path,
            http,
            session: Mutex::new(Session {
                token,
                base,
                term_id: term,
                login_post,
                login_user,
                demo: false,
                demo_templates: Vec::new(),
                demo_papers: HashMap::new(),
                demo_seq: 0,
            }),
            config_lock: Mutex::new(()),
            refresh_lock: tokio::sync::Mutex::new(()),
        });
        Ok(Self { inner })
    }

    fn session(&self) -> MutexGuard<'_, Session> {
        self.inner.session()
    }

    fn saved_account(&self) -> String {
        load_credentials_from(&self.inner.app_data_dir)
            .map(|c| c.user_name)
            .unwrap_or_default()
    }

    fn save_credentials(&self, user_name: &str, password: &str) -> Result<(), String> {
        let value = json!({"userName": user_name, "password": password});
        let bytes = serde_json::to_vec(&value).map_err(|e| e.to_string())?;
        crate::secrets::secret_save(&self.inner.app_data_dir, CREDENTIAL_KEY, &bytes)
    }

    fn clear_credentials(&self) -> Result<(), String> {
        crate::secrets::secret_delete(&self.inner.app_data_dir, CREDENTIAL_KEY)
    }

    fn api_client(&self) -> Result<api::Client, AppError> {
        let (token, base, term) = {
            let s = self.session();
            (s.token.clone(), s.base.clone(), s.term_id)
        };
        if token.is_empty() {
            return Err(AppError::new(
                "还没有登录：请先用学号密码登录。",
                401,
            ));
        }
        let inner = self.inner.clone();
        let refresh: api::RefreshFn = Arc::new(move |failed: String| {
            let inner = inner.clone();
            Box::pin(async move { inner.refresh_token(failed).await })
        });
        Ok(api::Client::new(self.inner.http.clone(), token, base, term)
            .with_timeout(Duration::from_secs(20))
            .on_unauthorized(refresh))
    }

    // ---- 配置 / 登录 ----

    pub async fn login(
        &self,
        user_name: &str,
        password: &str,
        remember: bool,
    ) -> Result<Value, AppError> {
        let user_name = user_name.trim();
        if user_name.is_empty() || password.is_empty() {
            return Err(AppError::new("请输入学号和密码", 400));
        }
        let (base, login_post, login_user, term) = {
            let s = self.session();
            (
                s.base.clone(),
                s.login_post.clone(),
                s.login_user.clone(),
                s.term_id,
            )
        };
        let data = match api::login_with_password(
            &self.inner.http,
            &base,
            user_name,
            password,
            Duration::from_secs(20),
            None,
        )
        .await
        {
            Ok(d) => d,
            Err(e) if e.network => {
                return Err(AppError::new(e.message, 502).with_code(e.code));
            }
            Err(e) => {
                let can_replay = !login_post.is_empty()
                    && (login_user.is_empty() || login_user == user_name);
                if !e.message.contains("账号或密码不正确") || !can_replay {
                    return Err(AppError::new(e.message, 400).with_code(e.code));
                }
                match api::verify_web_password(
                    &self.inner.http,
                    user_name,
                    password,
                    Duration::from_secs(15),
                )
                .await
                {
                    Err(ve) => {
                        return Err(AppError::new(
                            format!("校验密码时网络错误：{}", ve.message),
                            502,
                        ));
                    }
                    Ok(false) => {
                        return Err(AppError::new("账号或密码不正确，请检查后重试", 400)
                            .with_code(e.code));
                    }
                    Ok(true) => {}
                }
                match api::login_with_user_post(
                    &self.inner.http,
                    &base,
                    &login_post,
                    Duration::from_secs(20),
                    None,
                )
                .await
                {
                    Ok(d) => d,
                    Err(e2) if e2.network => {
                        return Err(AppError::new(e2.message, 502).with_code(e2.code));
                    }
                    Err(e2) => {
                        return Err(AppError::new(
                            format!(
                                "App 登录凭证已失效，请重新在手机上登录并导入 HAR：{}",
                                e2.message
                            ),
                            400,
                        )
                        .with_code(e2.code));
                    }
                }
            }
        };
        let token = data
            .get("token")
            .filter(|v| api::truthy(v))
            .map(|v| api::json_text(v).trim().to_string())
            .unwrap_or_default();
        if token.is_empty() {
            return Err(AppError::new("登录响应里没有 token", 502));
        }
        let mut c = api::Client::new(self.inner.http.clone(), token.clone(), base.clone(), term)
            .with_timeout(Duration::from_secs(20));
        let user_js = c
            .post_pairs(api::API_USERINFO, Vec::new())
            .await
            .map_err(|e| AppError::new(format!("登录校验失败：{}", e.message), 502).with_code(e.code))?;
        let mut user = user_js
            .get("data")
            .filter(|v| api::truthy(v))
            .cloned()
            .unwrap_or_else(|| json!({}));
        if !api::truthy(&user) {
            user = data.get("userInfo").cloned().unwrap_or_else(|| json!({}));
        }
        let new_term = match c.app_info().await {
            Ok(_) => c.term_id.or(term),
            Err(_) => term,
        };
        {
            let mut s = self.session();
            s.token = token.clone();
            s.base = base.clone();
            s.term_id = new_term;
            s.demo = false;
        }
        let _ = self.inner.persist_token(&token, &base, new_term);
        let saved = if remember {
            self.save_credentials(user_name, password).is_ok()
        } else {
            let _ = self.clear_credentials();
            false
        };
        Ok(json!({"user": user, "credentialSaved": saved}))
    }

    pub fn logout(&self, clear_saved: bool) -> Result<Value, AppError> {
        if self.session().demo {
            self.set_demo(false);
            return Ok(json!({"loggedOut": true, "cleared": false, "demo": true, "message": "已退出离线演示"}));
        }
        {
            let mut s = self.session();
            s.token.clear();
            if clear_saved {
                s.login_post.clear();
                s.login_user.clear();
            }
        }
        self.inner.update_config(|cfg| {
            cfg.remove("token");
            if clear_saved {
                cfg.remove("loginPost");
                cfg.remove("loginUser");
                cfg.remove("userPost");
            }
        })?;
        if clear_saved {
            self.clear_credentials()
                .map_err(|e| AppError::new(format!("清除本机凭据失败：{e}"), 500))?;
        }
        Ok(json!({"loggedOut": true, "cleared": clear_saved}))
    }

    pub async fn set_token(&self, token: &str) -> Result<Value, AppError> {
        let mut token = token.trim().to_string();
        if token.to_ascii_lowercase().starts_with("bearer ") {
            token = token
                .split_whitespace()
                .nth(1)
                .unwrap_or("")
                .trim()
                .to_string();
        }
        if token.is_empty() {
            return Err(AppError::new("token 是空的", 400));
        }
        let (base, old_term) = {
            let s = self.session();
            (s.base.clone(), s.term_id)
        };
        let mut c = api::Client::new(
            self.inner.http.clone(),
            token.clone(),
            base.clone(),
            old_term,
        )
        .with_timeout(Duration::from_secs(20));
        let js = c
            .post_pairs(api::API_USERINFO, Vec::new())
            .await
            .map_err(|e| {
                if e.network {
                    AppError::new(format!("网络错误：{}", e.message), 502).with_code(e.code)
                } else {
                    AppError::new(format!("token 验证失败：{}", e.message), 401)
                        .with_code(e.code)
                }
            })?;
        let data = js
            .get("data")
            .filter(|v| api::truthy(v))
            .cloned()
            .unwrap_or_else(|| json!({}));
        {
            let mut s = self.session();
            s.token = token.clone();
            s.demo = false;
            s.demo_templates.clear();
            s.demo_papers.clear();
        }
        let _ = self.inner.persist_token(&token, &base, old_term);
        let new_term = match c.app_info().await {
            Ok(_) => c.term_id.or(old_term),
            Err(_) => old_term,
        };
        {
            let mut s = self.session();
            if c.term_id.is_some() {
                s.term_id = new_term;
            }
        }
        if new_term != old_term {
            let _ = self.inner.persist_token(&token, &base, new_term);
        }
        Ok(data)
    }

    pub async fn set_har(&self, text: &str) -> Result<Value, AppError> {
        let har: Value = serde_json::from_str(text)
            .map_err(|e| AppError::new(format!("HAR 解析失败：{e}"), 400))?;
        let cands = api::har_token_candidates_from_obj(&har);
        let login_entries = api::har_login_entries_from_obj(&har);
        if cands.is_empty() && login_entries.is_empty() {
            return Err(AppError::new(
                "这份 HAR 里没有找到 token 或登录凭证（signin 请求/响应）",
                400,
            ));
        }
        let mut errors: Vec<String> = Vec::new();
        for item in &cands {
            match self.set_token(&item.token).await {
                Ok(data) => {
                    for le in &login_entries {
                        if !le.token.is_empty() && le.token == item.token {
                            let uid = text_or(data.get("userId"), "");
                            let uid = if uid.is_empty() {
                                text_or(data.get("userName"), "")
                            } else {
                                uid
                            };
                            self.inner.remember_login_post(&le.user_post, &uid)?;
                            break;
                        }
                    }
                    return Ok(data);
                }
                Err(e) => errors.push(e.message),
            }
        }
        let base = self.session().base.clone();
        for le in &login_entries {
            let data = match api::login_with_user_post(
                &self.inner.http,
                &base,
                &le.user_post,
                Duration::from_secs(20),
                None,
            )
            .await
            {
                Ok(d) => d,
                Err(e) => {
                    errors.push(e.message);
                    continue;
                }
            };
            let token = data
                .get("token")
                .filter(|v| api::truthy(v))
                .map(|v| api::json_text(v).trim().to_string())
                .unwrap_or_default();
            if token.is_empty() {
                continue;
            }
            match self.set_token(&token).await {
                Ok(user) => {
                    let uid = text_or(user.get("userId"), "");
                    let uid = if uid.is_empty() {
                        text_or(user.get("userName"), "")
                    } else {
                        uid
                    };
                    self.inner.remember_login_post(&le.user_post, &uid)?;
                    return Ok(user);
                }
                Err(e) => errors.push(e.message),
            }
        }
        let detail = errors
            .iter()
            .take(3)
            .cloned()
            .collect::<Vec<_>>()
            .join("；");
        Err(AppError::new(
            format!("HAR 里的 token 都无法使用：{detail}"),
            401,
        ))
    }

    pub async fn set_har_path(&self, path: &str) -> Result<Value, AppError> {
        let p = Path::new(path);
        if !p.exists() {
            return Err(AppError::new(format!("找不到 HAR 文件：{path}"), 400));
        }
        let bytes = fs::read(p).map_err(|e| AppError::new(format!("读取 HAR 失败：{e}"), 400))?;
        let text = String::from_utf8_lossy(&bytes).into_owned();
        self.set_har(&text).await
    }

    pub async fn auth_info(&self) -> Value {
        let demo = self.session().demo;
        if demo {
            let fx = demo_fixture();
            return json!({
                "ok": true,
                "user": fx.get("userinfo").cloned().unwrap_or_else(|| json!({})),
                "appInfo": fx.get("appinfo").cloned().unwrap_or_else(|| json!({})),
                "jwt": {"exp": null, "expiresAt": "", "daysLeft": null},
                "demo": true,
            });
        }
        if self.session().token.is_empty() {
            return json!({
                "ok": false,
                "code": 401,
                "error": "还没有登录，请先用学号密码登录。",
            });
        }
        let mut c = match self.api_client() {
            Ok(c) => c,
            Err(e) => {
                return json!({"ok": false, "code": e.code, "error": e.message});
            }
        };
        let user_res = c.post_pairs(api::API_USERINFO, Vec::new()).await;
        let user = match user_res {
            Ok(js) => js
                .get("data")
                .filter(|v| api::truthy(v))
                .cloned()
                .unwrap_or_else(|| json!({})),
            Err(e) => {
                return if e.network {
                    json!({"ok": false, "code": 0, "error": format!("网络错误：{}", e.message)})
                } else {
                    json!({
                        "ok": false,
                        "code": e.code,
                        "error": format!("登录已失效或未授权（{}）。请重新输入学号密码登录。", e.message),
                    })
                };
            }
        };
        let app = match c.app_info().await {
            Ok(a) => a,
            Err(e) => {
                return if e.network {
                    json!({"ok": false, "code": 0, "error": format!("网络错误：{}", e.message)})
                } else {
                    json!({
                        "ok": false,
                        "code": e.code,
                        "error": format!("登录已失效或未授权（{}）。请重新输入学号密码登录。", e.message),
                    })
                };
            }
        };
        if let Some(t) = c.term_id.filter(|t| *t != 0) {
            self.session().term_id = Some(t);
        }
        let current_token = self.session().token.clone();
        let claims = api::jwt_claims(&current_token);
        let exp_val = claims.get("exp").cloned().unwrap_or(Value::Null);
        let exp_truthy = api::truthy(&exp_val);
        let exp_out = if exp_truthy {
            exp_val.clone()
        } else {
            Value::Null
        };
        let (expires_at, days_left) = if exp_truthy {
            let exp_num = match &exp_val {
                Value::Number(n) => n.as_f64().unwrap_or(0.0),
                Value::String(s) => s.trim().parse::<f64>().unwrap_or(0.0),
                Value::Bool(b) => {
                    if *b {
                        1.0
                    } else {
                        0.0
                    }
                }
                _ => 0.0,
            };
            let expires = api::int_of(&exp_val)
                .map(api::fmt_ts)
                .unwrap_or_else(|| api::json_text(&exp_val));
            let days = ((exp_num - now_secs_f64()) / 86400.0 * 10.0).round() / 10.0;
            (expires, json!(days))
        } else {
            (String::new(), Value::Null)
        };
        json!({
            "ok": true,
            "user": user,
            "appInfo": app,
            "jwt": {"exp": exp_out, "expiresAt": expires_at, "daysLeft": days_left},
        })
    }

    // ---- 课程 / 考点 / 题型 ----

    pub async fn courses(&self) -> Result<Vec<Value>, AppError> {
        if self.session().demo {
            let fx = demo_fixture();
            return Ok(fx
                .get("courses")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default());
        }
        let mut c = self.api_client()?;
        let term = {
            let t = self.session().term_id;
            if t.unwrap_or(0) != 0 {
                t.unwrap_or(0)
            } else {
                c.term().await.map_err(|e| api_app_error(e, 502))?
            }
        };
        let js = c
            .post_pairs(
                api::API_MYSCORE2,
                vec![("termId".to_string(), term.to_string())],
            )
            .await
            .map_err(|e| api_app_error(e, 502))?;
        Ok(js
            .get("data")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default())
    }

    pub async fn points(&self, course_id: &Value) -> Result<Vec<Value>, AppError> {
        if self.session().demo {
            let fx = demo_fixture();
            return Ok(fx
                .get("points")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default());
        }
        let mut c = self.api_client()?;
        let js = c
            .post_pairs(
                api::API_SHAREPOINTS,
                vec![("courseId".to_string(), id_string(course_id))],
            )
            .await
            .map_err(|e| api_app_error(e, 502))?;
        Ok(js
            .get("data")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default())
    }

    pub async fn types(
        &self,
        course_id: &Value,
        knowledge_id: &Value,
    ) -> Result<Vec<Value>, AppError> {
        if self.session().demo {
            let fx = demo_fixture();
            let key = id_string(knowledge_id);
            return Ok(fx
                .get("types")
                .and_then(|t| t.get(&key))
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default());
        }
        let mut c = self.api_client()?;
        let js = c
            .post_pairs(
                api::API_TITLETYPEBYKNOWLEDGE,
                vec![
                    ("courseId".to_string(), id_string(course_id)),
                    ("knowledgeId".to_string(), id_string(knowledge_id)),
                ],
            )
            .await
            .map_err(|e| api_app_error(e, 502))?;
        Ok(js
            .get("data")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default())
    }

    // ---- 模板 ----

    pub fn templates(&self) -> Vec<Value> {
        match read_json_value(&self.inner.templates_path) {
            Some(Value::Array(a)) => a,
            Some(Value::Object(o)) => o
                .get("templates")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default(),
            _ => Vec::new(),
        }
    }

    fn templates_for_view(&self) -> Vec<Value> {
        let mut s = self.session();
        if s.demo {
            if s.demo_templates.is_empty() {
                s.demo_templates = demo_templates();
            }
            return s.demo_templates.clone();
        }
        drop(s);
        self.templates()
    }

    fn templates_for_edit(&self, guard: &mut Session) -> Vec<Value> {
        if guard.demo {
            if guard.demo_templates.is_empty() {
                guard.demo_templates = demo_templates();
            }
            guard.demo_templates.clone()
        } else {
            self.templates()
        }
    }

    fn persist_templates(&self, guard: &mut Session, ts: &[Value]) -> Result<(), AppError> {
        if guard.demo {
            guard.demo_templates = ts.to_vec();
            Ok(())
        } else {
            self.save_templates(ts)
        }
    }

    fn save_templates(&self, items: &[Value]) -> Result<(), AppError> {
        write_json_atomic(
            &self.inner.templates_path,
            &json!({"version": 1, "templates": items}),
        )
    }

    fn unique_template_id(existing: &HashSet<String>, base: &str, suffix: Option<usize>) -> String {
        if !existing.contains(base) {
            return base.to_string();
        }
        let first = match suffix {
            Some(n) => format!("{}-{}", base, n),
            None => format!("{}-1", base),
        };
        if !existing.contains(&first) {
            return first;
        }
        let mut n = 2usize;
        loop {
            let cand = format!("{}-{}", first, n);
            if !existing.contains(&cand) {
                return cand;
            }
            n += 1;
        }
    }

    pub fn create_template(&self, payload: &Value) -> Result<Value, AppError> {
        let mut guard = self.session();
        let mut ts = self.templates_for_edit(&mut guard);
        let mut t = clean_template(payload, None)?;
        let used: HashSet<String> = ts
            .iter()
            .map(|x| text_or(x.get("id"), ""))
            .collect();
        let base_id = text_or(t.get("id"), "");
        if used.contains(&base_id) {
            let cand = Self::unique_template_id(
                &used,
                &format!("tpl-{}", now_ms()),
                Some(ts.len()),
            );
            t.as_object_mut()
                .unwrap()
                .insert("id".into(), Value::String(cand));
        }
        ts.push(t.clone());
        self.persist_templates(&mut guard, &ts)?;
        Ok(t)
    }

    pub fn update_template(&self, tid: &str, payload: &Value) -> Result<Value, AppError> {
        let mut guard = self.session();
        let mut ts = self.templates_for_edit(&mut guard);
        let Some(pos) = ts
            .iter()
            .position(|x| text_or(x.get("id"), "") == tid)
        else {
            return Err(AppError::new("找不到这个考点模板", 404));
        };
        let old = ts[pos].clone();
        let mut t = clean_template(payload, Some(&old))?;
        if let Some(v) = payload.get("lastUsedAt") {
            if !v.is_null() {
                t.as_object_mut()
                    .unwrap()
                    .insert("lastUsedAt".into(), v.clone());
            }
        }
        ts[pos] = t.clone();
        self.persist_templates(&mut guard, &ts)?;
        Ok(t)
    }

    pub fn delete_template(&self, tid: &str) -> Result<String, AppError> {
        let mut guard = self.session();
        let ts = self.templates_for_edit(&mut guard);
        let ts2: Vec<Value> = ts
            .iter()
            .filter(|x| text_or(x.get("id"), "") != tid)
            .cloned()
            .collect();
        if ts2.len() == ts.len() {
            return Err(AppError::new("找不到这个考点模板", 404));
        }
        self.persist_templates(&mut guard, &ts2)?;
        Ok(tid.to_string())
    }

    pub fn duplicate_template(&self, tid: &str) -> Result<Value, AppError> {
        let mut guard = self.session();
        let mut ts = self.templates_for_edit(&mut guard);
        let Some(pos) = ts
            .iter()
            .position(|x| text_or(x.get("id"), "") == tid)
        else {
            return Err(AppError::new("找不到这个考点模板", 404));
        };
        let src = ts[pos].clone();
        let used: HashSet<String> = ts
            .iter()
            .map(|x| text_or(x.get("id"), ""))
            .collect();
        let new_id = Self::unique_template_id(&used, &format!("tpl-{}", now_ms()), None);
        let now = now_iso();
        let mut d = src.clone();
        if let Some(o) = d.as_object_mut() {
            o.insert("id".into(), Value::String(new_id));
            o.insert(
                "name".into(),
                Value::String(format!("{} 副本", text_or(src.get("name"), ""))),
            );
            o.insert("createdAt".into(), Value::String(now.clone()));
            o.insert("updatedAt".into(), Value::String(now));
            o.insert("lastUsedAt".into(), Value::Null);
        }
        ts.push(d.clone());
        self.persist_templates(&mut guard, &ts)?;
        Ok(d)
    }

    // ---- 试卷 / 图片 ----

    fn paper_path(&self, log_id: &str) -> PathBuf {
        self.inner.papers_dir.join(format!("{log_id}.json"))
    }

    fn paper_dir(&self, log_id: &str) -> Result<PathBuf, AppError> {
        if !safe_path_component(log_id) {
            return Err(AppError::new("logId 不合法", 400));
        }
        let d = self.inner.papers_dir.join(log_id);
        fs::create_dir_all(&d).map_err(|e| AppError::new(format!("创建图片目录失败: {e}"), 500))?;
        Ok(d)
    }

    pub fn get_paper_raw(&self, log_id: &str) -> Result<Value, AppError> {
        if !safe_path_component(log_id) {
            return Err(AppError::new(format!("找不到这份答卷（logId={log_id}）"), 404));
        }
        {
            let s = self.session();
            if s.demo {
                if let Some(p) = s.demo_papers.get(log_id) {
                    return Ok(p.clone());
                }
            }
        }
        let path = self.paper_path(log_id);
        if !path.is_file() {
            return Err(AppError::new(
                format!("找不到这份答卷（logId={log_id}）"),
                404,
            ));
        }
        match read_json_value(&path) {
            Some(v @ Value::Object(_)) => Ok(v),
            _ => Err(AppError::new(
                format!("答卷文件损坏（logId={log_id}）"),
                500,
            )),
        }
    }

    fn save_paper(&self, p: &Value) -> Result<(), AppError> {
        let log = text_or(p.get("logId"), "");
        if !safe_path_component(&log) {
            return Err(AppError::new("试卷 logId 不合法", 500));
        }
        let mut p = p.clone();
        if let Some(o) = p.as_object_mut() {
            o.insert("updatedAt".into(), Value::String(now_iso()));
        }
        {
            let mut s = self.session();
            if s.demo && s.demo_papers.contains_key(&log) {
                s.demo_papers.insert(log, p);
                return Ok(());
            }
        }
        write_json_atomic(&self.paper_path(&log), &p)
    }

    fn paper_images(&self, p: &Value) -> Map<String, Value> {
        let log = text_or(p.get("logId"), "");
        let mut out = Map::new();
        for (k, arr) in clean_images(p.get("images")) {
            let mut vals = Vec::new();
            if let Some(a) = arr.as_array() {
                for x in a {
                    let mut item = x.clone();
                    if let Some(o) = item.as_object_mut() {
                        let iid = text_or(o.get("id"), "");
                        o.insert(
                            "url".into(),
                            Value::String(format!("/api/papers/{log}/images/{iid}")),
                        );
                    }
                    vals.push(item);
                }
            }
            out.insert(k, Value::Array(vals));
        }
        out
    }

    pub fn paper_view(&self, p: &Value) -> Value {
        let title_infos = p
            .get("titleInfos")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let qs: Vec<Value> = title_infos
            .iter()
            .enumerate()
            .map(|(i, t)| normalize_question(t, i))
            .collect();
        let total: f64 = qs
            .iter()
            .map(|q| num_or(q.get("score"), 1.0))
            .sum();
        let images = self.paper_images(p);
        let result = match p.get("result") {
            Some(Value::Array(items)) => {
                let mut out = Vec::with_capacity(items.len());
                for (i, it) in items.iter().enumerate() {
                    let mut item = it.clone();
                    if let Some(o) = item.as_object_mut() {
                        let imgs = images
                            .get(&i.to_string())
                            .cloned()
                            .unwrap_or_else(|| json!([]));
                        o.insert("images".into(), imgs);
                    }
                    out.push(item);
                }
                Value::Array(out)
            }
            Some(other) => other.clone(),
            None => Value::Null,
        };
        let answers = p
            .get("answers")
            .filter(|v| api::truthy(v))
            .cloned()
            .unwrap_or_else(|| json!({}));
        json!({
            "logId": text_or(p.get("logId"), ""),
            "courseId": p.get("courseId").cloned().unwrap_or(Value::Null),
            "termId": p.get("termId").cloned().unwrap_or(Value::Null),
            "templateId": p.get("templateId").cloned().unwrap_or(Value::Null),
            "templateName": text_or(p.get("templateName"), ""),
            "createdAt": text_or(p.get("createdAt"), ""),
            "status": text_or(p.get("status"), "draft"),
            "demo": p.get("demo").map(api::truthy).unwrap_or(false),
            "demoNote": text_or(p.get("demoNote"), ""),
            "questionCount": qs.len(),
            "totalScore": total,
            "answers": answers,
            "questions": qs,
            "images": Value::Object(images),
            "result": result,
        })
    }

    pub fn papers(&self) -> Vec<Value> {
        let mut out: Vec<Value> = Vec::new();
        let demo_mode = self.session().demo;
        if !demo_mode {
        if let Ok(rd) = fs::read_dir(&self.inner.papers_dir) {
            for ent in rd.flatten() {
                let path = ent.path();
                if path.extension().and_then(|s| s.to_str()) != Some("json") {
                    continue;
                }
                let Some(p) = read_json_value(&path) else {
                    continue;
                };
                if !p.is_object() {
                    continue;
                }
                let infos = p
                    .get("titleInfos")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                let total: f64 = infos
                    .iter()
                    .map(|t| num_or(t.get("titleScroe"), 1.0))
                    .sum();
                out.push(json!({
                    "logId": text_or(p.get("logId"), ""),
                    "templateName": text_or(p.get("templateName"), ""),
                    "createdAt": text_or(p.get("createdAt"), ""),
                    "status": text_or(p.get("status"), "draft"),
                    "questionCount": infos.len(),
                    "totalScore": total,
                }));
            }
        }
        }
        let demo_papers: Vec<Value> = {
            let s = self.session();
            s.demo_papers.values().cloned().collect()
        };
        for p in demo_papers {
            let infos = p
                .get("titleInfos")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            let total: f64 = infos
                .iter()
                .map(|t| num_or(t.get("titleScroe"), 1.0))
                .sum();
            out.push(json!({
                "logId": text_or(p.get("logId"), ""),
                "templateName": text_or(p.get("templateName"), ""),
                "createdAt": text_or(p.get("createdAt"), ""),
                "status": text_or(p.get("status"), "draft"),
                "questionCount": infos.len(),
                "totalScore": total,
                "demo": true,
            }));
        }
        out.sort_by(|a, b| {
            let ca = text_or(a.get("createdAt"), "");
            let cb = text_or(b.get("createdAt"), "");
            cb.cmp(&ca)
        });
        out
    }

    pub fn paper(&self, log_id: &Value) -> Result<Value, AppError> {
        let log = must_log_id(log_id)?;
        let p = self.get_paper_raw(&log)?;
        Ok(self.paper_view(&p))
    }

    pub async fn build_paper(
        &self,
        course_id: &Value,
        template_id: &Value,
    ) -> Result<Value, AppError> {
        let cid = api::int_of(course_id)
            .ok_or_else(|| AppError::new(format!("课程 ID 不合法：{}", id_string(course_id)), 400))?;
        let tid = id_string(template_id);
        if self.session().demo {
            return self.demo_build(cid, &tid);
        }
        let ts = self.templates();
        let Some(tpl) = ts
            .iter()
            .find(|x| text_or(x.get("id"), "") == tid)
            .cloned()
        else {
            return Err(AppError::new("找不到这个考点模板", 404));
        };
        let items = tpl
            .get("items")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        if items.is_empty() {
            return Err(AppError::new("这个模板还没有考点规则", 400));
        }
        let mut c = self.api_client()?;
        let term = {
            let t = self.session().term_id;
            if t.unwrap_or(0) != 0 {
                t.unwrap_or(0)
            } else {
                c.term().await.map_err(|e| api_app_error(e, 502))?
            }
        };
        let mut pairs: Vec<(String, String)> = vec![("courseId".to_string(), cid.to_string())];
        for (i, it) in items.iter().enumerate() {
            for k in ["knowledgeId", "titleTypeId", "levelId", "questionNum", "score"] {
                let v = match it.get(k) {
                    Some(v) => api::json_text(v),
                    None => "0".to_string(),
                };
                pairs.push((format!("composeArgs[{i}][{k}]"), v));
            }
            pairs.push((format!("composeArgs[{i}][buildType]"), "0".to_string()));
            pairs.push((format!("composeArgs[{i}][nameLevel]"), "1".to_string()));
        }
        let res = c
            .post_pairs(api::API_PAPERDETAIL, pairs)
            .await
            .map_err(|e| api_app_error(e, 502))?;
        let data = res
            .get("data")
            .filter(|v| v.is_object())
            .cloned()
            .unwrap_or_else(|| json!({}));
        let log_id = data
            .get("logId")
            .filter(|v| api::truthy(v))
            .map(|v| api::json_text(v).trim().to_string())
            .unwrap_or_default();
        if log_id.is_empty() {
            return Err(AppError::new(
                format!("组卷没有返回 logId：{}", text_or(res.get("message"), "")),
                502,
            ));
        }
        if !safe_path_component(&log_id) {
            return Err(AppError::new(format!("组卷返回的 logId 不合法：{log_id}"), 502));
        }
        let infos = data
            .get("titleInfos")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let now = now_iso();
        let p = json!({
            "logId": log_id,
            "courseId": cid,
            "termId": term,
            "templateId": tid,
            "templateName": text_or(tpl.get("name"), ""),
            "createdAt": now,
            "status": "draft",
            "answers": {},
            "titleInfos": infos,
            "result": null,
        });
        write_json_atomic(&self.paper_path(&log_id), &p)?;
        let mut ts2 = self.templates();
        for old in ts2.iter_mut() {
            if text_or(old.get("id"), "") == tid {
                if let Some(o) = old.as_object_mut() {
                    o.insert("lastUsedAt".into(), Value::String(now_iso()));
                }
                self.save_templates(&ts2)?;
                break;
            }
        }
        Ok(self.paper_view(&p))
    }

    fn demo_build(&self, course_id: i64, template_id: &str) -> Result<Value, AppError> {
        let ts = self.templates_for_view();
        let Some(tpl) = ts
            .iter()
            .find(|x| text_or(x.get("id"), "") == template_id)
            .cloned()
        else {
            return Err(AppError::new("找不到这个考点模板", 404));
        };
        let items = tpl
            .get("items")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        if items.is_empty() {
            return Err(AppError::new("这个模板还没有考点规则", 400));
        }
        let fx = demo_fixture();
        struct PoolItem {
            kid: i64,
            tt: i64,
            lv: i64,
            t: Value,
            used: bool,
        }
        let mut pool: Vec<PoolItem> = Vec::new();
        for (log, tags) in DEMO_QUESTION_TAGS {
            let infos = fx
                .get("papers")
                .and_then(|p| p.get(*log))
                .and_then(|p| p.get("titleInfos"))
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            for (i, t) in infos.iter().take(tags.len()).enumerate() {
                let (kid, tt, lv) = tags[i];
                pool.push(PoolItem {
                    kid,
                    tt,
                    lv,
                    t: t.clone(),
                    used: false,
                });
            }
        }
        let mut picked: Vec<Value> = Vec::new();
        let mut exact = true;
        for it in &items {
            let need = std::cmp::max(1, int_or(it.get("questionNum"), 1)) as usize;
            let score = num_or(it.get("score"), 1.0);
            let kid = int_or(it.get("knowledgeId"), 0);
            let tid = int_or(it.get("titleTypeId"), 0);
            let lid = int_or(it.get("levelId"), 0);
            let mut got: Vec<usize> = Vec::new();
            for (pi, c) in pool.iter().enumerate() {
                if !c.used
                    && c.kid == kid
                    && c.tt == tid
                    && c.lv == lid
                    && got.len() < need
                {
                    got.push(pi);
                }
            }
            if got.len() < need {
                exact = false;
                let mut rest: Vec<usize> = pool
                    .iter()
                    .enumerate()
                    .filter(|(pi, c)| !c.used && !got.contains(pi))
                    .map(|(pi, _)| pi)
                    .collect();
                rest.sort_by_key(|&pi| {
                    let c = &pool[pi];
                    (c.kid != kid, c.tt != tid, c.lv != lid)
                });
                let take = need.saturating_sub(got.len());
                got.extend(rest.into_iter().take(take));
            }
            for pi in got {
                let ckid = pool[pi].kid;
                let ctt = pool[pi].tt;
                let clv = pool[pi].lv;
                pool[pi].used = true;
                let mut q = pool[pi].t.clone();
                if let Some(o) = q.as_object_mut() {
                    o.insert("titleScroe".into(), json!(score));
                    if (ckid, ctt, clv) == (kid, tid, lid) {
                        let tname = it
                            .get("titleTypeName")
                            .filter(|v| api::truthy(v))
                            .map(api::json_text)
                            .or_else(|| {
                                o.get("questionTypeName")
                                    .filter(|v| api::truthy(v))
                                    .map(api::json_text)
                            })
                            .unwrap_or_default();
                        o.insert("questionTypeName".into(), Value::String(tname));
                    }
                }
                picked.push(q);
            }
        }
        for (i, q) in picked.iter_mut().enumerate() {
            if let Some(o) = q.as_object_mut() {
                o.insert(
                    "titleNumber".into(),
                    Value::String(format!("{:02}", i + 1)),
                );
            }
        }
        let mut s = self.session();
        s.demo_seq += 1;
        let seq = s.demo_seq;
        let log = format!("demo-{seq}");
        let tpl_name = tpl
            .get("name")
            .filter(|v| api::truthy(v))
            .map(api::json_text)
            .unwrap_or_else(|| "离线演示".to_string());
        let note = if exact {
            String::new()
        } else {
            "离线演示：题库只有 16 道演示题，部分规则用相近题补齐".to_string()
        };
        let p = json!({
            "logId": log,
            "courseId": course_id,
            "termId": 39,
            "templateId": template_id,
            "templateName": tpl_name,
            "createdAt": now_iso(),
            "status": "draft",
            "answers": {},
            "titleInfos": picked,
            "result": null,
            "demo": true,
            "demoNote": note,
        });
        s.demo_papers.insert(log, p.clone());
        drop(s);
        Ok(self.paper_view(&p))
    }

    pub fn set_draft(&self, log_id: &Value, answers: &Value) -> Result<Value, AppError> {
        let log = must_log_id(log_id)?;
        let mut p = self.get_paper_raw(&log)?;
        let ans = if api::truthy(answers) {
            answers.clone()
        } else {
            json!({})
        };
        p.as_object_mut()
            .ok_or_else(|| AppError::new("答卷数据损坏", 500))?
            .insert("answers".into(), ans);
        self.save_paper(&p)?;
        Ok(json!({"saved": true}))
    }

    pub async fn submit_paper(
        &self,
        log_id: &Value,
        answers: &Value,
    ) -> Result<Value, AppError> {
        let log = must_log_id(log_id)?;
        if self.session().demo {
            return self.submit_demo_paper(&log, answers);
        }
        let mut p = self.get_paper_raw(&log)?;
        let p_obj = p
            .as_object_mut()
            .ok_or_else(|| AppError::new("答卷数据损坏", 500))?;
        let effective_answers = if api::truthy(answers) {
            answers.clone()
        } else {
            let existing = p_obj.get("answers").cloned().unwrap_or(Value::Null);
            if api::truthy(&existing) {
                existing
            } else {
                json!({})
            }
        };
        p_obj.insert("answers".into(), effective_answers.clone());
        let empty_map = Map::new();
        let ans_map = effective_answers.as_object().unwrap_or(&empty_map);
        let infos = p_obj
            .get("titleInfos")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let mut ex: Vec<Value> = Vec::with_capacity(infos.len());
        for (i, t) in infos.iter().enumerate() {
            let mut raw = ans_map.get(&i.to_string());
            if raw.is_none() || raw.map(|v| v.is_null()).unwrap_or(false) {
                let num_key = text_or(t.get("titleNumber"), "");
                raw = ans_map.get(&num_key);
            }
            let answer = resolve_answer(t, raw)?;
            ex.push(json!({
                "choicesSort": t.get("choicesSort").cloned().unwrap_or(Value::Null),
                "titleScroe": t.get("titleScroe").cloned().unwrap_or(Value::Null),
                "answer": answer,
                "modelId": t.get("modelId").cloned().unwrap_or(Value::Null),
                "answerProcess": null,
                "titleInforId": t.get("titleInforId").cloned().unwrap_or(Value::Null),
            }));
        }
        let course_id_val = p_obj.get("courseId").cloned().unwrap_or(Value::Null);
        let course_id_str = text_or(p_obj.get("courseId"), "");
        let mut c = self.api_client()?;
        let session_term = self.session().term_id.filter(|t| *t != 0);
        let p_term = p_obj.get("termId").and_then(api::int_of).filter(|t| *t != 0);
        let term = if let Some(t) = p_term.or(session_term) {
            t
        } else {
            c.term().await.map_err(|e| api_app_error(e, 502))?
        };
        let ex_value = Value::Array(ex.clone());
        let ex_json = serde_json::to_string(&ex_value)
            .map_err(|e| AppError::new(format!("序列化答题卡失败：{e}"), 500))?;
        let pairs = vec![
            ("courseId".to_string(), course_id_str),
            ("logId".to_string(), log.clone()),
            ("exerciseList".to_string(), ex_json),
            ("termId".to_string(), term.to_string()),
        ];
        let res = c
            .post_pairs(api::API_SUBMITPAPER, pairs)
            .await
            .map_err(|e| api_app_error(e, 502))?;
        p_obj.insert("status".into(), Value::String("submitted".to_string()));
        p_obj.insert("submittedAt".into(), Value::String(now_iso()));
        p_obj.insert("exerciseList".into(), ex_value);
        p_obj.insert(
            "submitMessage".into(),
            Value::String(text_or(res.get("message"), "")),
        );
        let saved_p = Value::Object(p_obj.clone());
        write_json_atomic(&self.paper_path(&log), &saved_p)?;
        match self.record_result_for(&course_id_val, &log).await {
            Ok(result) => {
                p_obj.insert("result".into(), Value::Array(result));
            }
            Err(_) => {
                p_obj.insert("result".into(), Value::Null);
            }
        }
        let final_p = Value::Object(p_obj.clone());
        write_json_atomic(&self.paper_path(&log), &final_p)?;
        Ok(json!({"ok": true, "paper": self.paper_view(&final_p)}))
    }

    fn submit_demo_paper(&self, log: &str, answers: &Value) -> Result<Value, AppError> {
        let mut p = self.get_paper_raw(log)?;
        let p_obj = p
            .as_object_mut()
            .ok_or_else(|| AppError::new("答卷数据损坏", 500))?;
        let effective_answers = if api::truthy(answers) {
            answers.clone()
        } else {
            let existing = p_obj.get("answers").cloned().unwrap_or(Value::Null);
            if api::truthy(&existing) {
                existing
            } else {
                json!({})
            }
        };
        p_obj.insert("answers".into(), effective_answers.clone());
        let empty_map = Map::new();
        let ans_map = effective_answers.as_object().unwrap_or(&empty_map);
        let fx = demo_fixture();
        let mut byinfo: HashMap<String, Value> = HashMap::new();
        if let Some(arr) = fx
            .get("traindetail")
            .and_then(|t| t.get("40940"))
            .and_then(Value::as_array)
        {
            for x in arr {
                byinfo.insert(text_or(x.get("titleInforId"), ""), x.clone());
            }
        }
        let infos = p_obj
            .get("titleInfos")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let mut res_items: Vec<Value> = Vec::new();
        for (i, t) in infos.iter().enumerate() {
            let info_id = text_or(t.get("titleInforId"), "");
            let detail = byinfo.get(&info_id).cloned().unwrap_or_else(|| t.clone());
            let mut item = normalize_detail(&detail, i, None);
            let default_score = num_or(item.get("score"), 1.0);
            let score = num_or(t.get("titleScroe"), default_score);
            let ua_raw = ans_map
                .get(&i.to_string())
                .filter(|v| api::truthy(v))
                .map(api::json_text)
                .unwrap_or_default();
            let ua = ua_raw.trim().to_string();
            if let Some(o) = item.as_object_mut() {
                o.insert("score".into(), json!(score));
                o.insert("userAnswer".into(), Value::String(ua));
            }
            res_items.push(item);
        }
        p_obj.insert("status".into(), Value::String("submitted".to_string()));
        p_obj.insert("result".into(), Value::Array(res_items));
        let final_p = Value::Object(p_obj.clone());
        self.session().demo_papers.insert(log.to_string(), final_p.clone());
        Ok(json!({
            "ok": true,
            "demo": true,
            "message": "离线演示：没有真的提交",
            "paper": self.paper_view(&final_p),
        }))
    }

    pub fn add_image(
        &self,
        log_id: &Value,
        idx: &Value,
        name: Option<&str>,
        mime: &str,
        raw: &[u8],
    ) -> Result<Value, AppError> {
        let log = must_log_id(log_id)?;
        let mime = mime
            .split(';')
            .next()
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase();
        let ext = match mime.as_str() {
            "image/png" => "png",
            "image/jpeg" => "jpg",
            "image/webp" => "webp",
            "image/gif" => "gif",
            _ => return Err(AppError::new("只支持 PNG、JPG、WebP、GIF 图片", 400)),
        };
        if raw.is_empty() {
            return Err(AppError::new("图片是空的", 400));
        }
        if raw.len() > IMG_MAX_BYTES {
            return Err(AppError::new("图片超过 8 MB，先压缩一下再上传", 400));
        }
        let key = std::cmp::max(0, int_or(Some(idx), 0));
        let mut p = self.get_paper_raw(&log)?;
        let mut images = clean_images(p.get("images"));
        let mut items = images
            .get(&key.to_string())
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        if items.len() >= IMG_PER_QUESTION {
            return Err(AppError::new("每题最多 6 张图片", 400));
        }
        let existing_ids: HashSet<String> = images
            .values()
            .filter_map(Value::as_array)
            .flat_map(|a| a.iter())
            .map(|x| text_or(x.get("id"), ""))
            .collect();
        let iid = loop {
            let cand = format!("img-{}-{:04x}", now_ms(), rand::random::<u16>());
            if !existing_ids.contains(&cand) {
                break cand;
            }
        };
        let default_name = format!("作答图片.{ext}");
        let nm = match name {
            Some(s) if !s.is_empty() => truncate_chars(s, 80),
            _ => default_name,
        };
        let dir = self.paper_dir(&log)?;
        let created = now_iso();
        let file_path = dir.join(format!("{iid}.{ext}"));
        atomic_write_bytes(&file_path, raw)?;
        let item = json!({
            "id": iid,
            "name": nm,
            "mime": mime,
            "size": raw.len(),
            "createdAt": created,
        });
        items.push(item.clone());
        images.insert(key.to_string(), Value::Array(items));
        p.as_object_mut()
            .ok_or_else(|| AppError::new("答卷数据损坏", 500))?
            .insert("images".into(), Value::Object(images));
        self.save_paper(&p)?;
        let mut out = item;
        if let Some(o) = out.as_object_mut() {
            o.insert(
                "url".into(),
                Value::String(format!("/api/papers/{log}/images/{iid}")),
            );
        }
        Ok(out)
    }

    pub fn remove_image(&self, log_id: &Value, image_id: &Value) -> Result<Value, AppError> {
        let log = must_log_id(log_id)?;
        let iid = id_string(image_id);
        if !safe_path_component(&iid) {
            return Err(AppError::new("找不到这张图片", 404));
        }
        let mut p = self.get_paper_raw(&log)?;
        let images = clean_images(p.get("images"));
        let mut out = Map::new();
        let mut removed = false;
        for (k, v) in images {
            let Some(arr) = v.as_array() else {
                continue;
            };
            let orig = arr.len();
            let keep: Vec<Value> = arr
                .iter()
                .filter(|x| text_or(x.get("id"), "") != iid)
                .cloned()
                .collect();
            if keep.len() != orig {
                removed = true;
            }
            if !keep.is_empty() {
                out.insert(k, Value::Array(keep));
            }
        }
        if !removed {
            return Err(AppError::new("找不到这张图片", 404));
        }
        p.as_object_mut()
            .ok_or_else(|| AppError::new("答卷数据损坏", 500))?
            .insert("images".into(), Value::Object(out));
        self.save_paper(&p)?;
        let dir = self.inner.papers_dir.join(&log);
        if let Ok(rd) = fs::read_dir(&dir) {
            let prefix = format!("{iid}.");
            for ent in rd.flatten() {
                if ent.file_name().to_string_lossy().starts_with(&prefix) {
                    let _ = fs::remove_file(ent.path());
                }
            }
        }
        Ok(json!({"removed": true}))
    }

    pub fn image_file(
        &self,
        log_id: &Value,
        image_id: &Value,
    ) -> Result<(PathBuf, String, String, String), AppError> {
        let log = must_log_id(log_id)?;
        let iid = id_string(image_id);
        if !safe_path_component(&iid) {
            return Err(AppError::new("找不到这张图片", 404));
        }
        let p = self.get_paper_raw(&log)?;
        let images = clean_images(p.get("images"));
        let mut meta: Option<Value> = None;
        'outer: for arr in images.values().filter_map(Value::as_array) {
            for x in arr {
                if text_or(x.get("id"), "") == iid {
                    meta = Some(x.clone());
                    break 'outer;
                }
            }
        }
        let Some(meta) = meta else {
            return Err(AppError::new("找不到这张图片", 404));
        };
        let mime = text_or(meta.get("mime"), "application/octet-stream");
        let name = text_or(meta.get("name"), "作答图片");
        let dir = self.inner.papers_dir.join(&log);
        if let Ok(rd) = fs::read_dir(&dir) {
            let prefix = format!("{iid}.");
            for ent in rd.flatten() {
                let fname = ent.file_name().to_string_lossy().to_string();
                let path = ent.path();
                if fname.starts_with(&prefix) && path.is_file() {
                    return Ok((path, mime, name, iid));
                }
            }
        }
        Err(AppError::new("找不到这张图片", 404))
    }

    pub fn image_data(&self, log_id: &Value, image_id: &Value) -> Result<Value, AppError> {
        let (path, mime, name, iid) = self.image_file(log_id, image_id)?;
        let bytes =
            fs::read(&path).map_err(|e| AppError::new(format!("读取图片失败：{e}"), 500))?;
        let b64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
        Ok(json!({
            "id": iid,
            "name": name,
            "mime": mime,
            "data_b64": b64,
            "data_url": format!("data:{mime};base64,{b64}"),
            "path": path.to_string_lossy(),
        }))
    }

    // ---- 训练记录 ----

    pub async fn records(&self, course_id: &Value) -> Result<Vec<Value>, AppError> {
        if self.session().demo {
            let fx = demo_fixture();
            return Ok(fx
                .get("records")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default());
        }
        let mut c = self.api_client()?;
        let js = c
            .post_pairs(
                api::API_TRAINRECORD,
                vec![("courseId".to_string(), id_string(course_id))],
            )
            .await
            .map_err(|e| api_app_error(e, 502))?;
        Ok(js
            .get("data")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default())
    }

    async fn record_result_for(
        &self,
        course_id: &Value,
        log_id: &str,
    ) -> Result<Vec<Value>, AppError> {
        let recs = self.records(course_id).await?;
        let Some(rec) = recs
            .iter()
            .find(|r| text_or(r.get("logId"), "") == log_id)
            .cloned()
        else {
            return Err(AppError::new("找不到这条训练记录", 404));
        };
        let td = rec
            .get("titleDetail")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let mut sm: HashMap<String, Value> = HashMap::new();
        let mut pairs: Vec<(String, String)> = vec![
            ("courseId".to_string(), id_string(course_id)),
            ("logId".to_string(), log_id.to_string()),
        ];
        for (i, x) in td.iter().enumerate() {
            let info = text_or(x.get("titleInforId"), "");
            let score = x.get("titleScore").cloned().unwrap_or(Value::Null);
            pairs.push((format!("titleDetails[{i}][titleInforId]"), info.clone()));
            pairs.push((
                format!("titleDetails[{i}][titleScore]"),
                api::json_text(&score),
            ));
            sm.insert(info, score);
        }
        let mut c = self.api_client()?;
        let js = c
            .post_pairs(api::API_TRAINDETAIL, pairs)
            .await
            .map_err(|e| api_app_error(e, 502))?;
        let data = js
            .get("data")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        Ok(data
            .iter()
            .enumerate()
            .map(|(i, t)| normalize_detail(t, i, Some(&sm)))
            .collect())
    }

    pub async fn record_detail(
        &self,
        course_id: &Value,
        log_id: &Value,
    ) -> Result<Value, AppError> {
        let log_str = id_string(log_id);
        let recs = self.records(course_id).await?;
        let Some(rec) = recs
            .iter()
            .find(|r| text_or(r.get("logId"), "") == log_str)
            .cloned()
        else {
            return Err(AppError::new(
                format!("找不到这条训练记录（logId={log_str}）"),
                404,
            ));
        };
        if self.session().demo {
            let fx = demo_fixture();
            let td = fx
                .get("traindetail")
                .and_then(|t| t.get(&log_str))
                .filter(|v| !v.is_null())
                .cloned();
            let td = match td {
                Some(v) => v.as_array().cloned().unwrap_or_default(),
                None => fx
                    .get("papers")
                    .and_then(|p| p.get(&log_str))
                    .and_then(|p| p.get("titleInfos"))
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default(),
            };
            let mut sm: HashMap<String, Value> = HashMap::new();
            if let Some(arr) = rec.get("titleDetail").and_then(Value::as_array) {
                for x in arr {
                    sm.insert(
                        text_or(x.get("titleInforId"), ""),
                        x.get("titleScore").cloned().unwrap_or(Value::Null),
                    );
                }
            }
            let items: Vec<Value> = td
                .iter()
                .enumerate()
                .map(|(i, t)| normalize_detail(t, i, Some(&sm)))
                .collect();
            return Ok(json!({"record": rec, "items": items}));
        }
        let items = self.record_result_for(course_id, &log_str).await?;
        Ok(json!({"record": rec, "items": items}))
    }

    // ---- 启动 ----

    pub async fn bootstrap(&self) -> Value {
        let mut auth = self.auth_info().await;
        let mut courses: Vec<Value> = Vec::new();
        if auth.get("ok").and_then(Value::as_bool) == Some(true) {
            match self.courses().await {
                Ok(c) => courses = c,
                Err(e) => {
                    auth = json!({"ok": false, "code": e.code, "error": e.message});
                }
            }
        }
        let (demo, has_token) = {
            let s = self.session();
            (s.demo, !s.demo && !s.token.is_empty())
        };
        let saved_user = if demo { String::new() } else { self.saved_account() };
        let papers = self.papers();
        let templates = self.templates_for_view();
        json!({
            "ok": true,
            "demo": demo,
            "hasToken": has_token,
            "auth": auth,
            "courses": courses,
            "templates": templates,
            "papers": papers,
            "savedUser": saved_user,
            "dataDir": if demo { String::new() } else { self.inner.root.to_string_lossy().to_string() },
        })
    }

    pub fn set_demo(&self, on: bool) -> Value {
        let mut s = self.session();
        s.demo = on;
        s.demo_papers.clear();
        s.demo_seq = 0;
        if on {
            s.demo_templates = demo_templates();
        } else {
            s.demo_templates.clear();
        }
        drop(s);
        json!({"ok": true, "demo": on})
    }
}

fn decode_image_payload(
    mime: Option<&str>,
    data: Option<&str>,
    data_b64: Option<&str>,
    bytes_b64: Option<&str>,
) -> Result<(String, Vec<u8>), AppError> {
    let chosen = data
        .filter(|s| !s.trim().is_empty())
        .or_else(|| data_b64.filter(|s| !s.trim().is_empty()))
        .or_else(|| bytes_b64.filter(|s| !s.trim().is_empty()))
        .ok_or_else(|| AppError::new("图片是空的", 400))?;
    let trimmed = chosen.trim();
    let (derived_mime, payload) = if trimmed.starts_with("data:") {
        let (head, body) = trimmed
            .split_once(',')
            .ok_or_else(|| AppError::new("图片 data URL 格式不正确", 400))?;
        let meta = &head[5..];
        let is_b64 = meta
            .split(';')
            .any(|p| p.trim().eq_ignore_ascii_case("base64"));
        if !is_b64 {
            return Err(AppError::new("图片 data URL 需要 base64 编码", 400));
        }
        let m = meta
            .split(';')
            .next()
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase();
        (m, body)
    } else {
        (String::new(), trimmed)
    };
    let final_mime = mime
        .map(|s| {
            s.split(';')
                .next()
                .unwrap_or("")
                .trim()
                .to_ascii_lowercase()
        })
        .filter(|s| !s.is_empty())
        .unwrap_or(derived_mime);
    let clean: String = payload
        .chars()
        .filter(|c| !c.is_ascii_whitespace())
        .collect();
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(clean.as_bytes())
        .or_else(|_| base64::engine::general_purpose::STANDARD_NO_PAD.decode(clean.as_bytes()))
        .or_else(|_| base64::engine::general_purpose::URL_SAFE.decode(clean.as_bytes()))
        .map_err(|_| AppError::new("图片 base64 解码失败", 400))?;
    Ok((final_mime, bytes))
}

fn with_ok(mut v: Value) -> Value {
    if let Some(o) = v.as_object_mut() {
        o.insert("ok".into(), Value::Bool(true));
    }
    v
}

// ---------------------------------------------------------------------------
// Tauri commands
// ---------------------------------------------------------------------------

#[tauri::command(rename_all = "snake_case")]
pub async fn shuyuan_bootstrap(state: State<'_, ShuyuanState>) -> Result<Value, String> {
    Ok(state.bootstrap().await)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn shuyuan_login(
    state: State<'_, ShuyuanState>,
    user_name: String,
    password: String,
    remember: Option<bool>,
) -> Result<Value, String> {
    let remember = remember.unwrap_or(true);
    let res = state
        .login(&user_name, &password, remember)
        .await
        .map_err(String::from)?;
    let user = res.get("user").cloned().unwrap_or_else(|| json!({}));
    let saved = res
        .get("credentialSaved")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    Ok(json!({
        "ok": true,
        "user": user,
        "credentialSaved": saved,
        "savedUser": state.saved_account(),
        "message": "登录成功",
    }))
}

#[tauri::command(rename_all = "snake_case")]
pub async fn shuyuan_logout(
    state: State<'_, ShuyuanState>,
    clear_saved: Option<bool>,
) -> Result<Value, String> {
    let res = state
        .logout(clear_saved.unwrap_or(false))
        .map_err(String::from)?;
    Ok(with_ok(res))
}

#[tauri::command(rename_all = "snake_case")]
pub async fn shuyuan_set_token(
    state: State<'_, ShuyuanState>,
    token: String,
) -> Result<Value, String> {
    let user = state.set_token(&token).await.map_err(String::from)?;
    Ok(json!({"ok": true, "user": user, "message": "token 已保存"}))
}

#[tauri::command(rename_all = "snake_case")]
pub async fn shuyuan_import_har_text(
    state: State<'_, ShuyuanState>,
    text: String,
) -> Result<Value, String> {
    let user = state.set_har(&text).await.map_err(String::from)?;
    Ok(json!({"ok": true, "user": user, "message": "已从 HAR 读取并保存 token"}))
}

#[tauri::command(rename_all = "snake_case")]
pub async fn shuyuan_import_har_path(
    state: State<'_, ShuyuanState>,
    path: String,
) -> Result<Value, String> {
    let user = state.set_har_path(&path).await.map_err(String::from)?;
    Ok(json!({"ok": true, "user": user, "message": "已从 HAR 读取并保存 token"}))
}

#[tauri::command(rename_all = "snake_case")]
pub async fn shuyuan_set_demo(
    state: State<'_, ShuyuanState>,
    on: Option<bool>,
) -> Result<Value, String> {
    Ok(state.set_demo(on.unwrap_or(false)))
}

#[tauri::command(rename_all = "snake_case")]
pub async fn shuyuan_auth_info(state: State<'_, ShuyuanState>) -> Result<Value, String> {
    Ok(state.auth_info().await)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn shuyuan_courses(state: State<'_, ShuyuanState>) -> Result<Value, String> {
    let courses = state.courses().await.map_err(String::from)?;
    Ok(json!({"ok": true, "courses": courses}))
}

#[tauri::command(rename_all = "snake_case")]
pub async fn shuyuan_templates(state: State<'_, ShuyuanState>) -> Result<Value, String> {
    Ok(json!({"ok": true, "templates": state.templates_for_view()}))
}

#[tauri::command(rename_all = "snake_case")]
pub async fn shuyuan_create_template(
    state: State<'_, ShuyuanState>,
    payload: Value,
) -> Result<Value, String> {
    let t = state.create_template(&payload).map_err(String::from)?;
    Ok(json!({"ok": true, "template": t}))
}

#[tauri::command(rename_all = "snake_case")]
pub async fn shuyuan_update_template(
    state: State<'_, ShuyuanState>,
    template_id: Value,
    payload: Value,
) -> Result<Value, String> {
    let tid = id_string(&template_id);
    let t = state
        .update_template(&tid, &payload)
        .map_err(String::from)?;
    Ok(json!({"ok": true, "template": t}))
}

#[tauri::command(rename_all = "snake_case")]
pub async fn shuyuan_delete_template(
    state: State<'_, ShuyuanState>,
    template_id: Value,
) -> Result<Value, String> {
    let tid = id_string(&template_id);
    let deleted = state.delete_template(&tid).map_err(String::from)?;
    Ok(json!({"ok": true, "deleted": deleted}))
}

#[tauri::command(rename_all = "snake_case")]
pub async fn shuyuan_duplicate_template(
    state: State<'_, ShuyuanState>,
    template_id: Value,
) -> Result<Value, String> {
    let tid = id_string(&template_id);
    let t = state.duplicate_template(&tid).map_err(String::from)?;
    Ok(json!({"ok": true, "template": t}))
}

#[tauri::command(rename_all = "snake_case")]
pub async fn shuyuan_points(
    state: State<'_, ShuyuanState>,
    course_id: Value,
) -> Result<Value, String> {
    let pts = state.points(&course_id).await.map_err(String::from)?;
    let count = pts.len();
    Ok(json!({"ok": true, "points": pts, "count": count}))
}

#[tauri::command(rename_all = "snake_case")]
pub async fn shuyuan_types(
    state: State<'_, ShuyuanState>,
    course_id: Value,
    knowledge_id: Value,
) -> Result<Value, String> {
    let types = state
        .types(&course_id, &knowledge_id)
        .await
        .map_err(String::from)?;
    Ok(json!({"ok": true, "types": types}))
}

#[tauri::command(rename_all = "snake_case")]
pub async fn shuyuan_papers(state: State<'_, ShuyuanState>) -> Result<Value, String> {
    Ok(json!({"ok": true, "papers": state.papers()}))
}

#[tauri::command(rename_all = "snake_case")]
pub async fn shuyuan_paper(
    state: State<'_, ShuyuanState>,
    log_id: Value,
) -> Result<Value, String> {
    let paper = state.paper(&log_id).map_err(String::from)?;
    Ok(json!({"ok": true, "paper": paper}))
}

#[tauri::command(rename_all = "snake_case")]
pub async fn shuyuan_build_paper(
    state: State<'_, ShuyuanState>,
    course_id: Value,
    template_id: Value,
) -> Result<Value, String> {
    let paper = state
        .build_paper(&course_id, &template_id)
        .await
        .map_err(String::from)?;
    Ok(json!({"ok": true, "paper": paper}))
}

#[tauri::command(rename_all = "snake_case")]
pub async fn shuyuan_save_draft(
    state: State<'_, ShuyuanState>,
    log_id: Value,
    answers: Option<Value>,
) -> Result<Value, String> {
    let ans = answers.unwrap_or_else(|| json!({}));
    let res = state
        .set_draft(&log_id, &ans)
        .map_err(String::from)?;
    Ok(with_ok(res))
}

#[tauri::command(rename_all = "snake_case")]
pub async fn shuyuan_submit_paper(
    state: State<'_, ShuyuanState>,
    log_id: Value,
    answers: Option<Value>,
) -> Result<Value, String> {
    let ans = answers.unwrap_or_else(|| json!({}));
    state
        .submit_paper(&log_id, &ans)
        .await
        .map_err(String::from)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn shuyuan_add_image(
    state: State<'_, ShuyuanState>,
    log_id: Value,
    idx: Option<Value>,
    name: Option<String>,
    mime: Option<String>,
    data: Option<String>,
    data_b64: Option<String>,
    bytes_b64: Option<String>,
) -> Result<Value, String> {
    let (eff_mime, bytes) = decode_image_payload(
        mime.as_deref(),
        data.as_deref(),
        data_b64.as_deref(),
        bytes_b64.as_deref(),
    )
    .map_err(String::from)?;
    let idx = idx.unwrap_or_else(|| json!(0));
    let image = state
        .add_image(&log_id, &idx, name.as_deref(), &eff_mime, &bytes)
        .map_err(String::from)?;
    Ok(json!({"ok": true, "image": image}))
}

#[tauri::command(rename_all = "snake_case")]
pub async fn shuyuan_remove_image(
    state: State<'_, ShuyuanState>,
    log_id: Value,
    image_id: Value,
) -> Result<Value, String> {
    let res = state
        .remove_image(&log_id, &image_id)
        .map_err(String::from)?;
    Ok(with_ok(res))
}

#[tauri::command(rename_all = "snake_case")]
pub async fn shuyuan_image_data(
    state: State<'_, ShuyuanState>,
    log_id: Value,
    image_id: Value,
) -> Result<Value, String> {
    let res = state
        .image_data(&log_id, &image_id)
        .map_err(String::from)?;
    Ok(with_ok(res))
}

#[tauri::command(rename_all = "snake_case")]
pub async fn shuyuan_records(
    state: State<'_, ShuyuanState>,
    course_id: Value,
) -> Result<Value, String> {
    let recs = state.records(&course_id).await.map_err(String::from)?;
    Ok(json!({"ok": true, "records": recs}))
}

#[tauri::command(rename_all = "snake_case")]
pub async fn shuyuan_record_detail(
    state: State<'_, ShuyuanState>,
    course_id: Value,
    log_id: Value,
) -> Result<Value, String> {
    let res = state
        .record_detail(&course_id, &log_id)
        .await
        .map_err(String::from)?;
    Ok(with_ok(res))
}

#[cfg(test)]
mod tests {
    use super::*;

    static TEST_SEQ: AtomicU64 = AtomicU64::new(0);

    struct TempDir(PathBuf);
    impl TempDir {
        fn new(tag: &str) -> Self {
            let seq = TEST_SEQ.fetch_add(1, Ordering::Relaxed);
            let p = std::env::temp_dir().join(format!(
                "shuyuan_rs_test_{}_{}_{}_{}",
                tag,
                std::process::id(),
                now_ms(),
                seq
            ));
            fs::create_dir_all(&p).unwrap();
            Self(p)
        }
    }
    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn sample_template_payload() -> Value {
        json!({
            "name": "高数期末冲刺",
            "note": "测试模板",
            "courseId": 101,
            "courseName": "高等数学",
            "items": [
                {"knowledgeId": 5, "knowledgeName": "不定积分", "titleTypeId": 2, "titleTypeName": "填空题", "levelId": 1, "levelName": "易", "questionNum": 2, "score": 5},
                {"knowledgeId": 1, "knowledgeName": "函数", "titleTypeId": 2, "titleTypeName": "填空题", "levelId": 1, "levelName": "易", "questionNum": 1, "score": 4}
            ]
        })
    }

    #[test]
    fn clean_template_validates_and_preserves_old_fields() {
        let old = json!({
            "id": "tpl-old-1", "name": "旧", "courseId": 101, "courseName": "高等数学",
            "createdAt": "2026-01-01T00:00:00+08:00", "updatedAt": "2026-01-01T00:00:00+08:00",
            "lastUsedAt": "2026-01-02T00:00:00+08:00",
            "items": [{"knowledgeId": 1, "titleTypeId": 1, "levelId": 1, "questionNum": 1, "score": 1}]
        });
        let payload = json!({
            "name": "  新名字  ", "note": " 备注 ", "items": [
                {"knowledgeId": 5, "knowledgeName": " 不定积分 ", "titleTypeId": 2, "levelId": 1, "questionNum": "3", "score": "6"}
            ]
        });
        let t = clean_template(&payload, Some(&old)).unwrap();
        assert_eq!(t["id"], "tpl-old-1");
        assert_eq!(t["name"], "新名字");
        assert_eq!(t["note"], "备注");
        assert_eq!(t["courseId"], 101);
        assert_eq!(t["courseName"], "高等数学");
        assert_eq!(t["createdAt"], "2026-01-01T00:00:00+08:00");
        assert_eq!(t["lastUsedAt"], "2026-01-02T00:00:00+08:00");
        assert_eq!(t["items"][0]["questionNum"], 3);
        assert_eq!(t["items"][0]["score"], 6);
        assert_eq!(t["items"][0]["knowledgeName"], "不定积分");

        assert!(clean_template(&json!({"name": "", "courseId": 101, "items": [{"knowledgeId": 1, "titleTypeId": 1, "levelId": 1}]}), None).is_err());
        assert!(clean_template(&json!({"name": "x".repeat(61), "courseId": 101, "items": [{"knowledgeId": 1, "titleTypeId": 1, "levelId": 1}]}), None).is_err());
        assert!(clean_template(&json!({"name": "x", "courseId": 0, "items": [{"knowledgeId": 1, "titleTypeId": 1, "levelId": 1}]}), None).is_err());
        assert!(clean_template(&json!({"name": "x", "courseId": 101, "items": []}), None).is_err());
        let bad_qty = json!({"name": "x", "courseId": 101, "items": [{"knowledgeId": 1, "titleTypeId": 1, "levelId": 1, "questionNum": 201, "score": 1}]});
        assert!(clean_template(&bad_qty, None).is_err());
        let bad_score = json!({"name": "x", "courseId": 101, "items": [{"knowledgeId": 1, "titleTypeId": 1, "levelId": 1, "questionNum": 1, "score": 101}]});
        assert!(clean_template(&bad_score, None).is_err());
        let missing = json!({"name": "x", "courseId": 101, "items": [{"knowledgeId": 0, "titleTypeId": 1, "levelId": 1}]});
        assert!(clean_template(&missing, None).is_err());
    }

    #[test]
    fn template_crud_and_duplicate() {
        let tmp = TempDir::new("tpl");
        let st = ShuyuanState::new(&tmp.0).unwrap();
        assert!(st.templates().is_empty());
        let t = st.create_template(&sample_template_payload()).unwrap();
        let id = t["id"].as_str().unwrap().to_string();
        assert!(id.starts_with("tpl-"));
        assert_eq!(st.templates().len(), 1);

        let upd = st.update_template(&id, &json!({
            "name": "改名后", "items": [{"knowledgeId": 1, "titleTypeId": 2, "levelId": 1, "questionNum": 1, "score": 2}],
            "lastUsedAt": "2026-02-02T00:00:00+08:00"
        })).unwrap();
        assert_eq!(upd["name"], "改名后");
        assert_eq!(upd["id"], id);
        assert_eq!(upd["lastUsedAt"], "2026-02-02T00:00:00+08:00");

        let dup = st.duplicate_template(&id).unwrap();
        assert_ne!(dup["id"].as_str().unwrap(), id);
        assert!(dup["name"].as_str().unwrap().ends_with(" 副本"));
        assert_eq!(st.templates().len(), 2);
        assert!(st.update_template("missing-id", &sample_template_payload()).is_err());

        let deleted = st.delete_template(&id).unwrap();
        assert_eq!(deleted, id);
        assert!(st.delete_template(&id).is_err());
        assert_eq!(st.templates().len(), 1);
    }

    #[test]
    fn demo_build_paper_view_draft_and_submit() {
        let tmp = TempDir::new("demo");
        let st = ShuyuanState::new(&tmp.0).unwrap();
        // 未登录 / 非 demo 的错误分支
        assert!(st.get_paper_raw("missing").is_err());
        st.set_demo(true);
        let t = st.create_template(&sample_template_payload()).unwrap();
        let tid = t["id"].clone();
        // 同步调用 demo_build，等价于 build_paper 的 demo 分支
        let view = st.demo_build(101, tid.as_str().unwrap()).unwrap();
        assert_eq!(view["demo"], true);
        assert_eq!(view["logId"], "demo-1");
        assert_eq!(view["status"], "draft");
        assert_eq!(view["questionCount"], 3);
        assert_eq!(view["questions"][0]["number"], "01");
        assert!(view["questions"][0]["stem"].as_str().unwrap().len() > 0);
        assert_eq!(view["totalScore"], 14.0);
        assert!(view["demoNote"].as_str().unwrap().contains("16"));
        // demo 卷只在内存，不落 papers/demo-1.json
        assert!(!st.paper_path("demo-1").exists());
        // papers 列表包含 demo 卷
        let list = st.papers();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0]["demo"], true);

        // 草稿保存 + 读取
        let saved = st.set_draft(&json!("demo-1"), &json!({"0": "A", "1": "B"})).unwrap();
        assert_eq!(saved["saved"], true);
        let p = st.paper(&json!("demo-1")).unwrap();
        assert_eq!(p["answers"]["0"], "A");

        // 提交 demo 卷
        let sub = st.submit_demo_paper("demo-1", &json!({"0": "C", "1": "D", "2": "x+y"})).unwrap();
        assert_eq!(sub["ok"], true);
        assert_eq!(sub["demo"], true);
        assert_eq!(sub["paper"]["status"], "submitted");
        assert_eq!(sub["paper"]["result"].as_array().unwrap().len(), 3);
        assert_eq!(sub["paper"]["result"][0]["userAnswer"], "C");
        // 不存在的卷 / 非法 logId
        assert!(st.set_draft(&json!("missing"), &json!({})).is_err());
        assert!(st.submit_demo_paper("missing", &json!({})).is_err());
        assert!(st.paper(&json!("../evil")).is_err());
    }

    #[test]
    fn resolve_answer_maps_letters_and_validates() {
        let q = json!({
            "titleNumber": "03", "titleTypeId": 1,
            "options": [
                {"displayValue": "A", "itemIndex": "4"},
                {"displayValue": "B", "itemIndex": "1"}
            ]
        });
        assert_eq!(resolve_answer(&q, Some(&json!("b"))).unwrap(), "1");
        assert_eq!(resolve_answer(&q, Some(&json!("A,b"))).unwrap(), "4,1");
        assert_eq!(resolve_answer(&q, Some(&json!("2"))).unwrap(), "2");
        assert!(resolve_answer(&q, Some(&json!("Z"))).is_err());
        assert_eq!(resolve_answer(&q, Some(&json!(""))).unwrap(), "");
        let text_q = json!({"titleNumber": "04", "titleTypeId": 2});
        assert_eq!(resolve_answer(&text_q, Some(&json!("x=1"))).unwrap(), "x=1");
    }

    #[test]
    fn demo_submit_missing_and_record_detail_error() {
        let tmp = TempDir::new("demoerr");
        let st = ShuyuanState::new(&tmp.0).unwrap();
        st.set_demo(true);
        // 没建模板时 demo 组卷失败
        assert!(st.demo_build(101, "nope").is_err());
        // 提交不存在的演示卷
        assert!(st.submit_demo_paper("demo-404", &json!({})).is_err());
    }

    #[test]
    fn image_storage_limits_and_paths() {
        let tmp = TempDir::new("img");
        let st = ShuyuanState::new(&tmp.0).unwrap();
        st.set_demo(true);
        let t = st.create_template(&sample_template_payload()).unwrap();
        let tid = t["id"].as_str().unwrap();
        let view = st.demo_build(101, tid).unwrap();
        let log = json!(view["logId"].as_str().unwrap());
        let raw = b"fake-png-bytes";
        let img = st.add_image(&log, &json!(0), Some(" 手写过程.png "), "image/png", raw).unwrap();
        let iid = img["id"].as_str().unwrap().to_string();
        assert_eq!(img["mime"], "image/png");
        assert_eq!(img["size"], raw.len());
        assert!(img["url"].as_str().unwrap().contains(&iid));

        // 文件确实落在 <data>/shuyuan/papers/demo-1/images/
        let img_dir = tmp.0.join("shuyuan").join("papers").join("demo-1");
        let files: Vec<String> = fs::read_dir(&img_dir)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().to_string())
            .collect();
        assert!(files.iter().any(|f| f == &format!("{iid}.png")), "{files:?}");

        // 再次打开 paper_view 带 images
        let p = st.paper(&log).unwrap();
        assert_eq!(p["images"]["0"][0]["id"], iid.as_str());

        // image_data 返回 data URL
        let data = st.image_data(&log, &json!(iid)).unwrap();
        assert_eq!(data["mime"], "image/png");
        assert_eq!(data["data_url"], format!("data:image/png;base64,{}", data["data_b64"].as_str().unwrap()));
        let decoded = base64::engine::general_purpose::STANDARD.decode(data["data_b64"].as_str().unwrap()).unwrap();
        assert_eq!(decoded, raw);

        // 不支持的类型 / 空数据 / 路径穿越
        assert!(st.add_image(&log, &json!(0), Some("x.txt"), "text/plain", b"abc").is_err());
        assert!(st.add_image(&log, &json!(0), None, "image/png", b"").is_err());
        assert!(st.add_image(&json!("../evil"), &json!(0), None, "image/png", b"abc").is_err());

        // 每题最多 6 张
        for i in 0..5 {
            st.add_image(&log, &json!(0), Some(&format!("p{i}.png")), "image/png", b"x").unwrap();
        }
        let err = st.add_image(&log, &json!(0), None, "image/png", b"x").unwrap_err();
        assert!(err.message.contains("6"));
        // 其他题号可以继续加
        st.add_image(&log, &json!(1), None, "image/jpeg", b"y").unwrap();
        // 超过 8MB
        let big = vec![0u8; IMG_MAX_BYTES + 1];
        let err = st.add_image(&log, &json!(2), None, "image/png", &big).unwrap_err();
        assert!(err.message.contains("8 MB"));

        // 删除
        let rm = st.remove_image(&log, &json!(iid)).unwrap();
        assert_eq!(rm["removed"], true);
        assert!(st.image_data(&log, &json!(iid)).is_err());
        assert!(st.remove_image(&log, &json!(iid)).is_err());
    }

    #[test]
    fn decode_image_payload_accepts_base64_and_data_url() {
        let b64 = base64::engine::general_purpose::STANDARD.encode(b"abc");
        let (m, b) = decode_image_payload(Some("image/png"), None, Some(&b64), None).unwrap();
        assert_eq!(m, "image/png");
        assert_eq!(b, b"abc");
        let url = format!("data:image/jpeg;base64,{b64}");
        let (m2, b2) = decode_image_payload(None, Some(&url), None, None).unwrap();
        assert_eq!(m2, "image/jpeg");
        assert_eq!(b2, b"abc");
        let (m3, _) = decode_image_payload(Some("image/webp; charset=x"), Some(&b64), None, None).unwrap();
        assert_eq!(m3, "image/webp");
        assert!(decode_image_payload(Some("image/png"), None, None, None).is_err());
        assert!(decode_image_payload(Some("image/png"), Some("%%%"), None, None).is_err());
    }

    #[test]
    fn config_legacy_structure_is_loaded_and_atomic() {
        let tmp = TempDir::new("cfg");
        let root = tmp.0.join("shuyuan");
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("config.json"), r#"{"token":"fake-token","base":"http://example.invalid/api/","term":7,"loginPost":"ZmFrZQ==","loginUser":"u1"}"#).unwrap();
        let st = ShuyuanState::new(&tmp.0).unwrap();
        {
            let s = st.session();
            assert_eq!(s.token, "fake-token");
            assert_eq!(s.base, "http://example.invalid/api");
            assert_eq!(s.term_id, Some(7));
            assert_eq!(s.login_post, "ZmFrZQ==");
            assert_eq!(s.login_user, "u1");
            assert!(!s.demo);
        }
        // 原子写覆盖旧内容且不残留 tmp
        write_json_atomic(&root.join("templates.json"), &json!({"version": 1, "templates": [{"id": "a"}]})).unwrap();
        write_json_atomic(&root.join("templates.json"), &json!({"version": 1, "templates": [{"id": "b"}]})).unwrap();
        let v = read_json_value(&root.join("templates.json")).unwrap();
        assert_eq!(v["templates"][0]["id"], "b");
        let leftovers: Vec<String> = fs::read_dir(&root)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().to_string())
            .filter(|n| n.ends_with(".tmp"))
            .collect();
        assert!(leftovers.is_empty(), "{leftovers:?}");
    }

    #[test]
    fn credentials_roundtrip_uses_secret_store_and_never_config() {
        let tmp = TempDir::new("cred");
        let st = ShuyuanState::new(&tmp.0).unwrap();
        assert_eq!(st.saved_account(), "");
        st.save_credentials("20260001", "fake-test-pass").unwrap();
        assert_eq!(st.saved_account(), "20260001");
        let loaded = load_credentials_from(&tmp.0).unwrap();
        assert_eq!(loaded.user_name, "20260001");
        assert_eq!(loaded.password, "fake-test-pass");
        // 配置文件中不出现密码
        let cfg_text = fs::read_to_string(tmp.0.join("shuyuan").join("config.json")).unwrap_or_default();
        assert!(!cfg_text.contains("fake-test-pass"));
        let blob = fs::read(
            tmp.0
                .join("secrets")
                .join(format!("{CREDENTIAL_KEY}.bin")),
        )
        .unwrap();
        assert!(!String::from_utf8_lossy(&blob).contains("fake-test-pass"));
        st.clear_credentials().unwrap();
        assert_eq!(st.saved_account(), "");
    }

    #[test]
    fn demo_resources_are_fictional_and_sanitized() {
        let fx = demo_fixture();
        let user = fx.get("userinfo").unwrap();
        assert_eq!(user["userId"], "DEMO-0001");
        assert_eq!(user["userName"], "演示同学");
        assert_eq!(user["college"], "示例学院");
        assert_eq!(user["className"], "演示班");
        assert_eq!(user["photo"], "");
        assert_eq!(fx["appinfo"]["school"], "示例大学");
        let text = fx.to_string();
        for bad in [
            "userAnswer", "userAnswerAlias", "userAnswerPhotos", "answerPhotos",
            "teacherReviews", "markUserId", "markInfo", "userTitleScore", "ProxyPin",
        ] {
            assert!(!text.contains(bad), "demo fixture should not contain {bad}");
        }
        let recs = fx["records"].as_array().unwrap();
        assert!(recs.len() >= 2);
        for r in recs {
            let log = r["logId"].as_str().unwrap();
            assert!(log.starts_with("demo-record-"), "unexpected record id");
            assert!(r["recordTitle"].as_str().unwrap().contains("演示"));
        }
        let pool_a = fx["papers"]["demo-pool-a"]["titleInfos"].as_array().unwrap();
        let pool_b = fx["papers"]["demo-pool-b"]["titleInfos"].as_array().unwrap();
        assert_eq!((pool_a.len(), pool_b.len()), (7, 9));
        for t in pool_a.iter().chain(pool_b.iter()) {
            assert!(t["titleInforId"].as_str().unwrap().starts_with("demo-q-"));
        }
        let templates = demo_templates();
        assert_eq!(templates.len(), 4);
        for t in &templates {
            assert!(t["id"].as_str().unwrap().starts_with("demo-tpl-"));
            assert!(t["name"].as_str().unwrap().contains("演示"));
            assert!(t["courseName"].as_str().unwrap().contains("演示"));
        }
    }

    #[tokio::test]
    async fn demo_mode_hides_real_local_data_and_is_isolated() {
        let tmp = TempDir::new("demo-isolated");
        let st = ShuyuanState::new(&tmp.0).unwrap();
        let real_tpl = json!({
            "id": "tpl-real-local", "name": "真实本机模板-PRIVATE", "note": "本机真实备注",
            "courseId": 101, "courseName": "高等数学",
            "createdAt": "2026-01-01T00:00:00+08:00", "updatedAt": "2026-01-01T00:00:00+08:00",
            "lastUsedAt": null,
            "items": [{"knowledgeId": 5, "knowledgeName": "不定积分", "titleTypeId": 2, "titleTypeName": "填空题", "levelId": 1, "levelName": "易", "questionNum": 1, "score": 1}]
        });
        fs::write(&st.inner.templates_path, serde_json::to_string(&json!({"version":1,"templates":[real_tpl]})).unwrap()).unwrap();
        fs::write(st.inner.papers_dir.join("40967.json"), serde_json::to_string(&json!({
            "logId":"40967","templateName":"真实本机试卷-PRIVATE","createdAt":"2026-01-01T00:00:00+08:00",
            "status":"draft","answers":{"0":"A"},"titleInfos":[{"title":"真实题目","titleScroe":1,"titleInforId":"private-1"}]
        })).unwrap()).unwrap();
        st.save_credentials("real-user-PRIVATE", "private-test-pass").unwrap();
        let real_tpl_bytes = fs::read(&st.inner.templates_path).unwrap();

        st.set_demo(true);
        let templates = st.templates_for_view();
        assert!(!templates.iter().any(|t| t["id"] == "tpl-real-local"));
        assert!(templates.iter().all(|t| t["id"].as_str().unwrap().starts_with("demo-tpl-")));
        let papers = st.papers();
        assert!(papers.is_empty(), "demo list must not read real local papers");
        let boot = st.bootstrap().await;
        let boot_text = boot.to_string();
        assert_eq!(boot["demo"], true);
        assert_eq!(boot["savedUser"], "");
        assert_eq!(boot["auth"]["user"]["userName"], "演示同学");
        for bad in ["PRIVATE", "real-user", "tpl-real-local", "40967", "真实本机"] {
            assert!(!boot_text.contains(bad), "demo bootstrap leaked {bad}");
        }
        let recs = st.records(&json!(101)).await.unwrap();
        assert!(!recs.is_empty());
        for r in &recs {
            assert!(r["logId"].as_str().unwrap().starts_with("demo-record-"));
        }
        let detail = st.record_detail(&json!(101), &json!("demo-record-1")).await.unwrap();
        assert!(!detail.to_string().contains("PRIVATE"));

        // 演示模式内新增/删除模板只影响内存，不得写真实 templates.json
        let created = st.create_template(&json!({
            "name": "演示里新增的模板", "courseId": 101,
            "items": [{"knowledgeId": 5, "titleTypeId": 2, "levelId": 1, "questionNum": 1, "score": 1}]
        })).unwrap();
        assert!(st.templates_for_view().iter().any(|t| t["id"] == created["id"]));
        st.delete_template(created["id"].as_str().unwrap()).unwrap();
        assert_eq!(fs::read(&st.inner.templates_path).unwrap(), real_tpl_bytes);

        // 演示内退出不清除真实凭据；关闭演示后恢复真实数据视图
        let out = st.logout(true).unwrap();
        assert_eq!(out["demo"], true);
        assert_eq!(st.saved_account(), "real-user-PRIVATE");
        st.set_demo(false);
        assert_eq!(st.templates_for_view()[0]["id"], "tpl-real-local");
        assert_eq!(st.papers().len(), 1);
        assert_eq!(st.papers()[0]["logId"], "40967");
        assert_eq!(fs::read(&st.inner.templates_path).unwrap(), real_tpl_bytes);
    }
}
