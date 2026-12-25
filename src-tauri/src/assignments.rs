//! 课程作业题库：保存导入的作业、作答判分、重置与平台元数据。

use crate::assign_online;
use crate::assign_parse;
use crate::storage::{atomic_write_json, now_iso, read_json};
use base64::Engine;
use regex::Regex;
use serde_json::{json, Map, Value};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::State;

pub struct AssignmentsState {
    data_dir: PathBuf,
    inner: Mutex<Value>,
}

impl AssignmentsState {
    pub fn new(dir: &Path) -> Result<Self, String> {
        std::fs::create_dir_all(dir).map_err(|e| format!("创建应用数据目录失败: {e}"))?;
        let path = dir.join("assignments.json");
        let mut store = read_json(&path).unwrap_or_else(|| json!({"version": 1, "updatedAt": now_iso(), "assignments": []}));
        if !store.is_object() {
            store = json!({"version": 1, "updatedAt": now_iso(), "assignments": []});
        }
        if !store.get("assignments").map(|x| x.is_array()).unwrap_or(false) {
            store["assignments"] = json!([]);
        }
        Ok(Self { data_dir: dir.to_path_buf(), inner: Mutex::new(store) })
    }

    fn path(&self) -> PathBuf {
        self.data_dir.join("assignments.json")
    }

    fn persist(&self, store: &Value) -> Result<(), String> {
        atomic_write_json(&self.path(), store)
    }

    fn lock(&self) -> Result<std::sync::MutexGuard<'_, Value>, String> {
        self.inner.lock().map_err(|_| "作业数据暂时被占用，请重试".to_string())
    }
}

fn list_of(store: &Value) -> Vec<Value> {
    store.get("assignments").and_then(|x| x.as_array()).cloned().unwrap_or_default()
}

fn sort_assignments(list: &mut Vec<Value>) {
    list.sort_by(|a, b| {
        let ta = a.get("updatedAt").and_then(|x| x.as_str()).unwrap_or("");
        let tb = b.get("updatedAt").and_then(|x| x.as_str()).unwrap_or("");
        tb.cmp(ta)
    });
}

fn boot_payload(store: &Value) -> Value {
    let mut list = list_of(store);
    sort_assignments(&mut list);
    json!({
        "ok": true,
        "platforms": assign_online::platforms(),
        "assignments": list,
        "updatedAt": store.get("updatedAt").cloned().unwrap_or(Value::Null),
    })
}

#[tauri::command(rename_all = "snake_case")]
pub fn assignment_bootstrap(state: State<'_, AssignmentsState>) -> Result<Value, String> {
    let store = state.lock()?;
    Ok(boot_payload(&store))
}

#[tauri::command(rename_all = "snake_case")]
pub fn assignment_parse_local(path: String) -> Result<Value, String> {
    assign_parse::parse_local_path(&path)
}

#[tauri::command(rename_all = "snake_case")]
pub fn assignment_parse_upload(file_name: String, data_base64: String) -> Result<Value, String> {
    let clean: String = data_base64.chars().filter(|c| !c.is_whitespace()).collect();
    if clean.len() > 48 * 1024 * 1024 { return Err("文件过大（超过 32MB），请拆分后再导入".into()); }
    let bytes = base64::engine::general_purpose::STANDARD.decode(clean.as_bytes()).map_err(|_| "文件上传数据无效".to_string())?;
    assign_parse::parse_upload(&file_name, &bytes)
}

#[tauri::command(rename_all = "snake_case")]
pub fn assignment_parse_text(text: String, title: Option<String>) -> Result<Value, String> {
    assign_parse::parse_text_draft(&text, title.unwrap_or_default().trim())
}

#[tauri::command(rename_all = "snake_case")]
pub async fn assignment_fetch_online(platform: String, cookie: String, url: String, course_id: String, host: String) -> Result<Value, String> {
    assign_online::fetch_online(&platform, &cookie, &url, &course_id, &host).await
}

fn questions_to_map(list: &Value, prefix: &str) -> Map<String, Value> {
    let mut m = Map::new();
    if let Some(arr) = list.get(prefix).and_then(|x| x.as_array()) {
        for (i, q) in arr.iter().enumerate() {
            let qid = q.get("id").and_then(|x| x.as_str()).map(|s| s.to_string()).unwrap_or_else(|| format!("{prefix}-{i}"));
            m.insert(qid, q.clone());
        }
    }
    m
}

fn normalize_tf_text(s: &str) -> Option<bool> {
    let t = s.trim().trim_matches(|c: char| "【】[]（）() .。:：".contains(c)).to_lowercase();
    if t.is_empty() { return None; }
    if ["对", "正确", "√", "✓", "true", "t", "是", "yes", "y", "1", "a"].iter().any(|x| t == *x) { return Some(true); }
    if ["错", "错误", "×", "✗", "x", "false", "f", "否", "no", "n", "0", "b"].iter().any(|x| t == *x) { return Some(false); }
    if t.starts_with('对') || t.starts_with("正确") || t.starts_with('√') { return Some(true); }
    if t.starts_with('错') || t.starts_with("错误") || t.starts_with('×') { return Some(false); }
    None
}

fn parse_choice_index(s: &str, opt_count: usize) -> Option<usize> {
    let t = s.trim();
    if t.is_empty() { return None; }
    if let Ok(re) = Regex::new(r"(?i)(?:^|[\s:：【（(])([A-H])(?:[.．、:：\s）)]|$)") {
        if let Some(c) = re.captures(t) {
            let b = c.get(1)?.as_str().to_uppercase().as_bytes().first().copied()?;
            if (b'A'..=b'H').contains(&b) {
                let idx = (b - b'A') as usize;
                if idx < opt_count { return Some(idx); }
            }
        }
    }
    let cleaned = t.trim_matches(|c: char| "【】[]（）() .。:：".contains(c));
    let bytes = cleaned.as_bytes();
    if bytes.len() == 1 && (b'A'..=b'H').contains(&bytes[0].to_ascii_uppercase()) {
        let idx = (bytes[0].to_ascii_uppercase() - b'A') as usize;
        if idx < opt_count { return Some(idx); }
    }
    if let Ok(n) = cleaned.parse::<usize>() {
        if n < opt_count { return Some(n); }
    }
    None
}

fn normalize_question(q: &Value, idx: usize) -> Result<Value, String> {
    let stem = q.get("stem").and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
    if stem.is_empty() { return Err(format!("第 {} 题缺少题干", idx + 1)); }
    if stem.chars().count() > 20000 { return Err(format!("第 {} 题题干过长（超过 20000 字）", idx + 1)); }
    let raw_type = q.get("type").and_then(|x| x.as_str()).unwrap_or("short");
    let qtype = match raw_type {
        "choice" | "single" | "multiple" | "multi" => "choice",
        "tf" | "judge" => "tf",
        "blank" | "fill" => "blank",
        _ => "short",
    };
    let mut opts: Vec<String> = Vec::new();
    if qtype == "choice" {
        if let Some(arr) = q.get("opts").and_then(|x| x.as_array()) {
            for o in arr {
                let s = o.as_str().map(|x| x.trim().to_string()).unwrap_or_default();
                if !s.is_empty() { opts.push(s.chars().take(2000).collect()); }
            }
        }
        if opts.len() < 2 { return Err(format!("第 {} 题是选择题，至少需要两个选项", idx + 1)); }
        if opts.len() > 8 { opts.truncate(8); }
    } else if qtype == "tf" {
        opts = Vec::new();
    } else if qtype == "blank" || qtype == "short" {
        opts = Vec::new();
    }

    let ans_text_in = match q.get("ansText") {
        Some(Value::String(s)) => s.trim().to_string(),
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::Bool(b)) => if *b { "对".into() } else { "错".into() },
        _ => String::new(),
    };
    let ans_in = q.get("ans").cloned().unwrap_or(Value::Null);

    let mut ans_out = Value::Null;
    let mut ans_text = match qtype {
        "blank" | "short" => ans_text_in.clone(),
        _ => String::new(),
    };
    match qtype {
        "choice" => {
            let idx_ans = parse_choice_index(&ans_text_in, opts.len()).or_else(|| match &ans_in {
                Value::Number(n) => n.as_u64().map(|x| x as usize).filter(|x| *x < opts.len()),
                Value::String(s) => parse_choice_index(s, opts.len()),
                _ => None,
            });
            if let Some(i) = idx_ans {
                ans_out = json!(i);
                ans_text = if ans_text_in.is_empty() || ans_text_in.chars().count() <= 2 {
                    ((b'A' + i as u8) as char).to_string()
                } else { ans_text_in.clone() };
            } else {
                ans_text = ans_text_in.clone();
            }
        }
        "tf" => {
            let b = normalize_tf_text(&ans_text_in).or_else(|| match &ans_in {
                Value::Bool(b) => Some(*b),
                Value::String(s) => normalize_tf_text(s),
                Value::Number(n) => n.as_i64().map(|x| x != 0),
                _ => None,
            });
            if let Some(b) = b {
                ans_out = json!(b);
                ans_text = if b { "对".into() } else { "错".into() };
            } else {
                ans_text = ans_text_in.clone();
            }
        }
        _ => {}
    }
    if ans_text.chars().count() > 20000 { return Err(format!("第 {} 题答案过长", idx + 1)); }

    let mut out = Map::new();
    out.insert("id".into(), json!(q.get("id").and_then(|x| x.as_str()).filter(|s| !s.trim().is_empty()).map(|s| s.to_string()).unwrap_or_else(|| format!("q-{}", &uuid::Uuid::new_v4().simple().to_string()[..10]))));
    out.insert("type".into(), json!(qtype));
    out.insert("stem".into(), json!(stem));
    out.insert("opts".into(), json!(opts));
    out.insert("ans".into(), ans_out);
    out.insert("ansText".into(), json!(ans_text));
    out.insert("exp".into(), json!(q.get("exp").and_then(|x| x.as_str()).unwrap_or("").trim().chars().take(20000).collect::<String>()));
    out.insert("section".into(), json!(q.get("section").and_then(|x| x.as_str()).unwrap_or("").trim()));
    if let Some(sc) = q.get("score").and_then(|x| x.as_f64()) { out.insert("score".into(), json!(sc)); }
    if q.get("hasCode").and_then(|x| x.as_bool()).unwrap_or(false) { out.insert("hasCode".into(), json!(true)); }
    Ok(Value::Object(out))
}

#[tauri::command(rename_all = "snake_case")]
pub fn assignment_save(state: State<'_, AssignmentsState>, draft: Value) -> Result<Value, String> {
    let title = draft.get("title").and_then(|x| x.as_str()).unwrap_or("").trim().chars().take(100).collect::<String>();
    let title = if title.is_empty() { "未命名作业".to_string() } else { title };
    let course = draft.get("course").and_then(|x| x.as_str()).unwrap_or("").trim().chars().take(60).collect::<String>();
    let platform = draft.get("platform").and_then(|x| x.as_str()).unwrap_or("local").trim().to_string();
    let platform = if platform.is_empty() { "local".to_string() } else { platform };
    let source = draft.get("source").and_then(|x| x.as_str()).unwrap_or("").trim().chars().take(400).collect::<String>();
    let due_date = draft.get("dueDate").and_then(|x| x.as_str()).unwrap_or("").trim().chars().take(40).collect::<String>();
    let platform_name = draft.get("platformName").and_then(|x| x.as_str()).filter(|s| !s.trim().is_empty()).map(|s| s.to_string()).unwrap_or_else(|| assign_parse::platform_name(&platform).to_string());
    let raw_qs = draft.get("questions").and_then(|x| x.as_array()).cloned().unwrap_or_default();
    if raw_qs.is_empty() { return Err("没有可导入的题目，至少保留一道题".into()); }
    if raw_qs.len() > 500 { return Err("单份作业题目过多（超过 500 题），请分拆导入".into()); }
    let mut questions: Vec<Value> = Vec::new();
    let mut seen_ids: HashSet<String> = HashSet::new();
    for (i, q) in raw_qs.iter().enumerate() {
        if q.get("_skip").and_then(|x| x.as_bool()).unwrap_or(false) { continue; }
        let mut nq = normalize_question(q, i)?;
        let mut id = nq.get("id").and_then(|x| x.as_str()).unwrap_or("").to_string();
        if id.is_empty() || seen_ids.contains(&id) {
            id = format!("asgq-{}", &uuid::Uuid::new_v4().simple().to_string()[..12]);
            nq["id"] = json!(id);
        }
        seen_ids.insert(id);
        questions.push(nq);
    }
    if questions.is_empty() { return Err("没有可导入的题目，至少保留一道题".into()); }

    let now = now_iso();
    let mut store = state.lock()?;
    let id = format!("asg-{}", &uuid::Uuid::new_v4().simple().to_string()[..12]);
    let assignment = json!({
        "id": id,
        "title": title,
        "course": course,
        "platform": platform,
        "platformName": platform_name,
        "source": source,
        "format": draft.get("format").and_then(|x| x.as_str()).unwrap_or(""),
        "dueDate": due_date,
        "createdAt": now,
        "updatedAt": now,
        "questions": questions,
        "progress": {},
    });
    let mut list = list_of(&store);
    list.push(assignment.clone());
    sort_assignments(&mut list);
    store["assignments"] = json!(list);
    store["updatedAt"] = json!(now);
    store["version"] = json!(1);
    if let Err(e) = state.persist(&store) {
        // 回滚内存状态
        if let Some(arr) = store.get_mut("assignments").and_then(|x| x.as_array_mut()) {
            arr.retain(|x| x.get("id").and_then(|v| v.as_str()) != Some(id.as_str()));
        }
        return Err(e);
    }
    Ok(json!({"ok": true, "assignment": assignment, "assignments": list}))
}

fn find_pos(list: &[Value], id: &str) -> Option<usize> {
    list.iter().position(|x| x.get("id").and_then(|v| v.as_str()) == Some(id))
}

#[tauri::command(rename_all = "snake_case")]
pub fn assignment_delete(state: State<'_, AssignmentsState>, id: String) -> Result<Value, String> {
    let mut store = state.lock()?;
    let mut list = list_of(&store);
    let Some(pos) = find_pos(&list, &id) else { return Err("这份作业不存在或已删除".into()); };
    list.remove(pos);
    let now = now_iso();
    store["assignments"] = json!(list);
    store["updatedAt"] = json!(now);
    state.persist(&store)?;
    Ok(json!({"ok": true, "assignments": list}))
}

fn correct_answer_display(q: &Value) -> String {
    let qtype = q.get("type").and_then(|x| x.as_str()).unwrap_or("short");
    match qtype {
        "choice" => {
            let opts = q.get("opts").and_then(|x| x.as_array()).cloned().unwrap_or_default();
            let idx = q.get("ans").and_then(|x| x.as_u64()).map(|x| x as usize).or_else(|| {
                q.get("ansText").and_then(|x| x.as_str()).and_then(|s| parse_choice_index(s, opts.len()))
            });
            if let Some(i) = idx {
                let letter = (b'A' + i as u8) as char;
                let opt = opts.get(i).and_then(|x| x.as_str()).unwrap_or("");
                if opt.is_empty() { letter.to_string() } else { format!("{letter}. {opt}") }
            } else { q.get("ansText").and_then(|x| x.as_str()).unwrap_or("").to_string() }
        }
        "tf" => {
            let b = q.get("ans").and_then(|x| x.as_bool()).or_else(|| q.get("ansText").and_then(|x| x.as_str()).and_then(normalize_tf_text));
            match b { Some(true) => "对".into(), Some(false) => "错".into(), None => "".into() }
        }
        _ => q.get("ansText").and_then(|x| x.as_str()).unwrap_or("").to_string(),
    }
}

fn norm_text_for_compare(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '（' => '(', '）' => ')', '，' => ',', '：' => ':', '；' => ';', '　' => ' ', '’' | '‘' => '\'', '“' | '”' => '"',
            _ => c,
        })
        .filter(|c| !c.is_whitespace())
        .flat_map(|c| c.to_lowercase())
        .collect()
}

fn split_blank_alternatives(s: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for part in s.split(['\n', ';', '；']) {
        for sub in part.split(" 或 ").flat_map(|p| p.split("或").collect::<Vec<_>>()) {
            let _ = sub;
        }
    }
    // 使用更保守的分隔：换行、分号、" 或 "（两侧空白），避免拆开 C 语言表达式
    for line in s.lines() {
        for semi in line.split([';', '；']) {
            for alt in semi.split(" 或 ") {
                let t = alt.trim();
                if !t.is_empty() { out.push(t.to_string()); }
            }
        }
    }
    out
}

/// 纯判分函数：返回 {correct: bool|null, needsSelf, answerText, explanation, userAnswer}
pub fn grade_question(q: &Value, answer: &Value) -> Value {
    let qtype = q.get("type").and_then(|x| x.as_str()).unwrap_or("short");
    let answer_text = correct_answer_display(q);
    let explanation = q.get("exp").and_then(|x| x.as_str()).unwrap_or("").to_string();
    let user_text = match answer {
        Value::String(s) => s.trim().to_string(),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => if *b { "对".to_string() } else { "错".to_string() },
        Value::Null => String::new(),
        _ => answer.to_string(),
    };
    let (correct, needs_self): (Option<bool>, bool) = match qtype {
        "choice" => {
            let opts = q.get("opts").and_then(|x| x.as_array()).cloned().unwrap_or_default();
            let expected = q.get("ans").and_then(|x| x.as_u64()).map(|x| x as usize).or_else(|| {
                q.get("ansText").and_then(|x| x.as_str()).and_then(|s| parse_choice_index(s, opts.len()))
            });
            let got = match answer {
                Value::Number(n) => n.as_u64().map(|x| x as usize).filter(|x| *x < opts.len()),
                Value::String(s) => parse_choice_index(s, opts.len()).or_else(|| {
                    opts.iter().position(|o| o.as_str().map(|x| x.trim() == s.trim()).unwrap_or(false))
                }),
                _ => None,
            };
            match expected {
                Some(e) => (Some(got == Some(e)), false),
                None => (None, true),
            }
        }
        "tf" => {
            let expected = q.get("ans").and_then(|x| x.as_bool()).or_else(|| q.get("ansText").and_then(|x| x.as_str()).and_then(normalize_tf_text));
            let got = match answer {
                Value::Bool(b) => Some(*b),
                Value::String(s) => normalize_tf_text(s),
                Value::Number(n) => n.as_i64().map(|x| x != 0),
                _ => None,
            };
            match expected {
                Some(e) => (Some(got == Some(e)), false),
                None => (None, true),
            }
        }
        "blank" => {
            let expected_raw = q.get("ansText").and_then(|x| x.as_str()).unwrap_or("");
            if expected_raw.trim().is_empty() {
                (None, true)
            } else {
                let got = norm_text_for_compare(&user_text);
                let alts = split_blank_alternatives(expected_raw);
                let ok = if alts.is_empty() { norm_text_for_compare(expected_raw) == got }
                    else { alts.iter().any(|a| norm_text_for_compare(a) == got) };
                // 若用户答案与完整参考答案（含前后多空）一致也判对
                let ok = ok || (!expected_raw.trim().is_empty() && norm_text_for_compare(expected_raw) == got);
                (Some(ok), false)
            }
        }
        _ => (None, true),
    };
    let user_display = match answer {
        Value::Number(n) if qtype == "choice" => n.as_u64().and_then(|i| if (i as usize) < 8 { Some(((b'A' + i as u8) as char).to_string()) } else { None }).unwrap_or(user_text.clone()),
        _ => user_text.clone(),
    };
    json!({
        "correct": correct,
        "needsSelf": needs_self,
        "answerText": answer_text,
        "explanation": explanation,
        "userAnswer": user_display,
    })
}

fn refresh_assignment_timestamp(a: &mut Value, now: &str) {
    if let Some(obj) = a.as_object_mut() {
        obj.insert("updatedAt".into(), json!(now));
    }
}

#[tauri::command(rename_all = "snake_case")]
pub fn assignment_answer(state: State<'_, AssignmentsState>, id: String, question_id: String, answer: Value) -> Result<Value, String> {
    let mut store = state.lock()?;
    let mut list = list_of(&store);
    let Some(apos) = find_pos(&list, &id) else { return Err("这份作业不存在或已删除".into()); };
    let Some(qs) = list[apos].get("questions").and_then(|x| x.as_array()).cloned() else { return Err("作业题目数据损坏".into()); };
    let Some(q) = qs.iter().find(|x| x.get("id").and_then(|v| v.as_str()) == Some(question_id.as_str())).cloned() else {
        return Err("这道题不存在或已删除".into());
    };
    let result = grade_question(&q, &answer);
    let now = now_iso();
    let progress = list[apos].get_mut("progress").and_then(|x| x.as_object_mut()).ok_or_else(|| "作业进度数据损坏".to_string())?;
    let prev_attempts = progress.get(&question_id).and_then(|x| x.get("attempts")).and_then(|x| x.as_u64()).unwrap_or(0);
    let user_answer = result.get("userAnswer").cloned().unwrap_or(Value::Null);
    progress.insert(question_id.clone(), json!({
        "userAnswer": user_answer,
        "correct": result.get("correct").cloned().unwrap_or(Value::Null),
        "pendingSelf": result.get("needsSelf").and_then(|x| x.as_bool()).unwrap_or(false),
        "attempts": prev_attempts + 1,
        "at": now,
    }));
    refresh_assignment_timestamp(&mut list[apos], &now);
    let assignment = list[apos].clone();
    store["assignments"] = json!(list);
    store["updatedAt"] = json!(now);
    state.persist(&store)?;
    Ok(json!({"ok": true, "result": result, "assignment": assignment, "assignments": list}))
}

#[tauri::command(rename_all = "snake_case")]
pub fn assignment_self(state: State<'_, AssignmentsState>, id: String, question_id: String, correct: bool) -> Result<Value, String> {
    let mut store = state.lock()?;
    let mut list = list_of(&store);
    let Some(apos) = find_pos(&list, &id) else { return Err("这份作业不存在或已删除".into()); };
    let Some(qs) = list[apos].get("questions").and_then(|x| x.as_array()).cloned() else { return Err("作业题目数据损坏".into()); };
    if !qs.iter().any(|x| x.get("id").and_then(|v| v.as_str()) == Some(question_id.as_str())) { return Err("这道题不存在或已删除".into()); }
    let now = now_iso();
    let progress = list[apos].get_mut("progress").and_then(|x| x.as_object_mut()).ok_or_else(|| "作业进度数据损坏".to_string())?;
    let mut entry = progress.get(&question_id).cloned().unwrap_or_else(|| json!({}));
    entry["correct"] = json!(correct);
    entry["pendingSelf"] = json!(false);
    entry["at"] = json!(now);
    progress.insert(question_id.clone(), entry);
    refresh_assignment_timestamp(&mut list[apos], &now);
    let assignment = list[apos].clone();
    store["assignments"] = json!(list);
    store["updatedAt"] = json!(now);
    state.persist(&store)?;
    Ok(json!({"ok": true, "assignment": assignment, "assignments": list}))
}

#[tauri::command(rename_all = "snake_case")]
pub fn assignment_reset(state: State<'_, AssignmentsState>, id: String, question_id: Option<String>) -> Result<Value, String> {
    let mut store = state.lock()?;
    let mut list = list_of(&store);
    let Some(apos) = find_pos(&list, &id) else { return Err("这份作业不存在或已删除".into()); };
    let now = now_iso();
    let progress = list[apos].get_mut("progress").and_then(|x| x.as_object_mut()).ok_or_else(|| "作业进度数据损坏".to_string())?;
    match question_id {
        Some(qid) if !qid.trim().is_empty() => { progress.remove(qid.trim()); }
        _ => progress.clear(),
    }
    refresh_assignment_timestamp(&mut list[apos], &now);
    let assignment = list[apos].clone();
    store["assignments"] = json!(list);
    store["updatedAt"] = json!(now);
    state.persist(&store)?;
    Ok(json!({"ok": true, "assignment": assignment, "assignments": list}))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_choice() -> Value {
        json!({"id":"q1","type":"choice","stem":"1+1=?","opts":["1","2","3"],"ans":1,"ansText":"B"})
    }

    #[test]
    fn grades_choice_letter_and_index() {
        let q = sample_choice();
        let r = grade_question(&q, &json!("B"));
        assert_eq!(r["correct"], true);
        assert_eq!(r["needsSelf"], false);
        let r2 = grade_question(&q, &json!(2));
        assert_eq!(r2["correct"], false);
        assert_eq!(r2["answerText"], "B. 2");
    }

    #[test]
    fn grades_tf_and_blank_alternatives() {
        let tf = json!({"type":"tf","stem":"地球是圆的","ans":true,"ansText":"对"});
        assert_eq!(grade_question(&tf, &json!("正确"))["correct"], true);
        assert_eq!(grade_question(&tf, &json!("×"))["correct"], false);
        let blank = json!({"type":"blank","stem":"1+1=____","ansText":"2 或 二"});
        assert_eq!(grade_question(&blank, &json!(" 2 "))["correct"], true);
        assert_eq!(grade_question(&blank, &json!("二"))["correct"], true);
        assert_eq!(grade_question(&blank, &json!("3"))["correct"], false);
        let expr = json!({"type":"blank","stem":"","ansText":"(x>10&&x<100)||(x<0)"});
        assert_eq!(grade_question(&expr, &json!("(x>10 && x<100) || (x<0)"))["correct"], true);
    }

    #[test]
    fn short_question_needs_self_review() {
        let q = json!({"type":"short","stem":"证明题","ansText":"参考答案","exp":"解析"});
        let r = grade_question(&q, &json!("我的作答"));
        assert!(r["correct"].is_null());
        assert_eq!(r["needsSelf"], true);
        assert_eq!(r["answerText"], "参考答案");
    }

    #[test]
    fn normalizes_question_types_and_choice_answers() {
        let q = normalize_question(&json!({"type":"choice","stem":"题干","opts":["甲","乙","丙"],"ansText":"C. 丙"}), 0).unwrap();
        assert_eq!(q["type"], "choice");
        assert_eq!(q["ans"], 2);
        let q2 = normalize_question(&json!({"type":"tf","stem":"判断","ansText":"错误"}), 1).unwrap();
        assert_eq!(q2["ans"], false);
        assert_eq!(q2["ansText"], "错");
        assert!(normalize_question(&json!({"type":"choice","stem":"题干","opts":["只有一项"]}), 0).is_err());
        assert!(normalize_question(&json!({"type":"short","stem":"  "}), 0).is_err());
    }

    #[test]
    fn boot_payload_sorted_and_platforms_present() {
        let store = json!({"version":1,"updatedAt":"now","assignments":[
            {"id":"a","updatedAt":"2026-01-01"},
            {"id":"b","updatedAt":"2026-01-02"}
        ]});
        let b = boot_payload(&store);
        assert_eq!(b["assignments"][0]["id"], "b");
        assert_eq!(b["platforms"].as_array().unwrap().len(), 5);
    }
}
