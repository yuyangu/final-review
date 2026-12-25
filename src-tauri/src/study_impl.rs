use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use tauri::State;

const BANK_JSON: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../assets/bank.json"));
const DAY_MS: u64 = 24 * 60 * 60 * 1000;
const INTERVALS: [u64; 5] = [1, 2, 4, 7, 15];
const GRADUATE_STREAK: u32 = 3;

fn bank_value() -> &'static Value {
    static BANK: OnceLock<Value> = OnceLock::new();
    BANK.get_or_init(|| serde_json::from_str(BANK_JSON).unwrap_or_else(|_| json!({"subjects":[],"chapters":[],"questions":[]})))
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn val_u64(v: Option<&Value>) -> u64 {
    v.and_then(|x| x.as_u64())
        .or_else(|| v.and_then(|x| x.as_i64()).map(|n| n.max(0) as u64))
        .or_else(|| v.and_then(|x| x.as_f64()).map(|f| f.round().max(0.0) as u64))
        .unwrap_or(0)
}

fn default_schema() -> u32 {
    2
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AnswerStat {
    #[serde(default)]
    pub right: u32,
    #[serde(default)]
    pub wrong: u32,
    #[serde(default)]
    pub total: u32,
    #[serde(default)]
    pub updated_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct WrongRec {
    #[serde(default)]
    pub qid: String,
    #[serde(default)]
    pub count: u32,
    #[serde(default)]
    pub streak: u32,
    #[serde(default)]
    pub last_wrong_at: u64,
    #[serde(default)]
    pub due_at: u64,
    #[serde(default)]
    pub mastered: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chapter_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub snapshot: Option<Value>,
    #[serde(default)]
    pub updated_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct StateData {
    #[serde(default = "default_schema")]
    schema_version: u32,
    #[serde(default)]
    mastered_points: Vec<String>,
    #[serde(default)]
    cards: BTreeMap<String, i64>,
    #[serde(default)]
    answered: BTreeMap<String, AnswerStat>,
    #[serde(default)]
    wrong: BTreeMap<String, WrongRec>,
    #[serde(default)]
    exam_dates: BTreeMap<String, String>,
    #[serde(default)]
    exam_overrides: BTreeMap<String, String>,
    #[serde(default)]
    settings: Map<String, Value>,
    #[serde(flatten)]
    extra: Map<String, Value>,
}

impl Default for StateData {
    fn default() -> Self {
        Self {
            schema_version: default_schema(),
            mastered_points: Vec::new(),
            cards: BTreeMap::new(),
            answered: BTreeMap::new(),
            wrong: BTreeMap::new(),
            exam_dates: BTreeMap::new(),
            exam_overrides: BTreeMap::new(),
            settings: Map::new(),
            extra: Map::new(),
        }
    }
}

pub struct StudyState {
    data_dir: PathBuf,
    inner: Mutex<StateData>,
}

impl StudyState {
    fn state_path(&self) -> PathBuf {
        self.data_dir.join("study.json")
    }
    fn save(&self, data: &StateData) -> Result<(), String> {
        let path = self.state_path();
        let text = serde_json::to_string_pretty(data).map_err(|e| format!("状态序列化失败: {e}"))?;
        crate::storage::atomic_write_bytes(&path, text.as_bytes())
    }
    fn lock(&self) -> std::sync::MutexGuard<'_, StateData> {
        self.inner.lock().unwrap_or_else(|p| p.into_inner())
    }
    pub fn new(data_dir: &Path) -> Result<Self, String> {
        fs::create_dir_all(data_dir).map_err(|e| format!("创建数据目录失败: {e}"))?;
        let state = load_or_migrate(data_dir);
        Ok(Self {
            data_dir: data_dir.to_path_buf(),
            inner: Mutex::new(state),
        })
    }
    pub fn reload_from_disk(&self) -> Result<(), String> {
        let mut guard = self.lock();
        *guard = load_or_migrate(&self.data_dir);
        Ok(())
    }
    pub fn export_sync(&self) -> Result<Value, String> {
        serde_json::to_value(&*self.lock()).map_err(|e| e.to_string())
    }
    pub fn apply_sync(&self, merged: Value) -> Result<(), String> {
        let data: StateData = serde_json::from_value(merged).map_err(|e| format!("同步数据格式错误: {e}"))?;
        let mut guard = self.lock();
        *guard = data;
        self.save(&guard)
    }
    pub fn get_view(&self) -> Value {
        state_view(&self.lock())
    }
}

fn load_or_migrate(data_dir: &Path) -> StateData {
    let state_path = data_dir.join("study.json");
    if let Ok(text) = fs::read_to_string(&state_path) {
        if let Ok(v) = serde_json::from_str::<StateData>(&text) {
            return v;
        }
    }
    let mut st = StateData::default();
    if let Some(v) = crate::storage::read_json(&data_dir.join("progress.json")) {
        if let Some(arr) = v.get("mastered").and_then(|x| x.as_array()) {
            st.mastered_points = arr.iter().map(|x| x.as_str().unwrap_or("").to_string()).filter(|s| !s.is_empty()).collect();
        }
        if let Some(obj) = v.get("cards").and_then(|x| x.as_object()) {
            for (k, val) in obj {
                st.cards.insert(k.clone(), val.as_i64().or_else(|| val.as_f64().map(|f| f.round() as i64)).unwrap_or(0));
            }
        }
        if let Some(obj) = v.get("answered").and_then(|x| x.as_object()) {
            for (k, val) in obj {
                let (right, wrong) = if let Some(arr) = val.as_array() {
                    (
                        arr.first().and_then(|x| x.as_u64()).or_else(|| arr.first().and_then(|x| x.as_f64()).map(|f| f.round() as u64)).unwrap_or(0) as u32,
                        arr.get(1).and_then(|x| x.as_u64()).or_else(|| arr.get(1).and_then(|x| x.as_f64()).map(|f| f.round() as u64)).unwrap_or(0) as u32,
                    )
                } else if let Ok(a) = serde_json::from_value::<AnswerStat>(val.clone()) {
                    (a.right, a.wrong)
                } else {
                    (0, 0)
                };
                st.answered.insert(k.clone(), AnswerStat { right, wrong, total: right + wrong, updated_at: 0 });
            }
        }
        if let Some(obj) = v.get("exams").or_else(|| v.get("examDates")).and_then(|x| x.as_object()) {
            for (k, val) in obj {
                if let Some(s) = val.as_str() {
                    st.exam_dates.insert(k.clone(), s.to_string());
                    st.exam_overrides.insert(k.clone(), s.to_string());
                }
            }
        }
    }
    if let Some(v) = crate::storage::read_json(&data_dir.join("wrongbook.json")) {
        if let Some(obj) = v.as_object() {
            for (qid, val) in obj {
                if let Some(m) = val.as_object() {
                    let rec = WrongRec {
                        qid: qid.clone(),
                        count: val_u64(m.get("count")) as u32,
                        streak: val_u64(m.get("streak")) as u32,
                        last_wrong_at: val_u64(m.get("lastWrongAt")),
                        due_at: val_u64(m.get("dueAt")),
                        mastered: m.get("mastered").and_then(|x| x.as_bool()).unwrap_or(false),
                        updated_at: val_u64(m.get("lastWrongAt")),
                        ..Default::default()
                    };
                    if rec.count > 0 || rec.due_at > 0 || rec.mastered {
                        st.wrong.insert(qid.clone(), rec);
                    }
                }
            }
        }
    }
    st
}

fn find_question<'a>(qid: &str) -> Option<&'a Value> {
    bank_value().get("questions")?.as_array()?.iter().find(|q| q.get("id").and_then(|x| x.as_str()) == Some(qid))
}

fn chapter_subject(ch: Option<&str>) -> String {
    let Some(ch) = ch else { return String::new() };
    bank_value()
        .get("chapters")
        .and_then(|x| x.as_array())
        .and_then(|arr| arr.iter().find(|c| c.get("id").and_then(|x| x.as_str()) == Some(ch)))
        .and_then(|c| c.get("subject").and_then(|x| x.as_str()))
        .unwrap_or("")
        .to_string()
}

fn normalize_text(s: &str) -> String {
    let mut out = String::new();
    for mut c in s.chars() {
        if c == '\u{3000}' {
            c = ' ';
        } else if ('\u{FF01}'..='\u{FF5E}').contains(&c) {
            c = char::from_u32(c as u32 - 0xFEE0).unwrap_or(c);
        }
        if c == ' ' || c == '\t' || c == '\n' || c == '\r' {
            continue;
        }
        out.push(c.to_ascii_lowercase());
    }
    out
}

fn to_bool_user(s: &str) -> Option<bool> {
    let t = normalize_text(s);
    if t.is_empty() {
        return None;
    }
    let c = t.chars().next().unwrap();
    if "对正确是yt√".contains(c) || t == "true" || t == "yes" {
        Some(true)
    } else if "错误否xf×".contains(c) || t == "false" || t == "no" {
        Some(false)
    } else {
        None
    }
}

fn option_index(input: &str, size: usize) -> i64 {
    let t = normalize_text(input);
    let Some(c) = t.chars().next() else { return -1 };
    if c.is_ascii_lowercase() {
        let idx = (c as u8 - b'a') as i64;
        if idx < size as i64 { return idx; }
    }
    if ('1'..='9').contains(&c) {
        let idx = c as i64 - '1' as i64;
        if idx < size as i64 { return idx; }
    }
    -1
}

fn question_correct(q: &Value, input: &str) -> bool {
    if input.trim().is_empty() {
        return false;
    }
    let ty = q.get("type").and_then(|x| x.as_str()).unwrap_or("");
    match ty {
        "short" => false,
        "choice" => {
            let size = q.get("opts").and_then(|x| x.as_array()).map(|a| a.len()).unwrap_or(0);
            let idx = option_index(input, size);
            let ans = match q.get("ans") {
                Some(Value::Number(n)) => n.as_i64(),
                Some(Value::String(s)) => Some(option_index(s, size)),
                _ => None,
            };
            ans == Some(idx)
        }
        "tf" => {
            let truth = q.get("ansText").and_then(|x| x.as_str()).and_then(to_bool_user)
                .or_else(|| q.get("ans").and_then(|x| x.as_bool()));
            to_bool_user(input).zip(truth).map(|(a, b)| a == b).unwrap_or(false)
        }
        _ => {
            let truth = q.get("ansText").and_then(|x| x.as_str()).map(String::from)
                .or_else(|| q.get("ans").and_then(|x| x.as_str()).map(String::from))
                .unwrap_or_default();
            let n = normalize_text(input);
            truth.split('|').any(|alt| normalize_text(alt) == n)
        }
    }
}

fn answer_display(q: &Value) -> String {
    let ty = q.get("type").and_then(|x| x.as_str()).unwrap_or("");
    if ty == "choice" {
        let size = q.get("opts").and_then(|x| x.as_array()).map(|a| a.len()).unwrap_or(0);
        let idx = q.get("ans").and_then(|x| x.as_i64()).unwrap_or(-1);
        if idx >= 0 && (idx as usize) < size {
            let letter = (b'A' + idx as u8) as char;
            let text = q.get("opts").and_then(|x| x.as_array()).and_then(|a| a.get(idx as usize)).and_then(|x| x.as_str()).unwrap_or("");
            return format!("{letter}. {text}");
        }
    }
    q.get("ansText").and_then(|x| x.as_str()).map(String::from)
        .or_else(|| q.get("ans").map(|x| x.to_string().trim_matches('"').to_string()))
        .unwrap_or_default()
}

fn next_due(last_wrong_at: u64, streak: u32) -> u64 {
    let i = (streak as usize).min(INTERVALS.len() - 1);
    last_wrong_at + INTERVALS[i] * DAY_MS
}

fn state_view(st: &StateData) -> Value {
    let remembered: Vec<String> = st.cards.iter().filter(|(_, &v)| v > 0).map(|(k, _)| k.clone()).collect();
    let mut v = serde_json::to_value(st).unwrap_or_else(|_| json!({}));
    if let Some(obj) = v.as_object_mut() {
        obj.insert("rememberedCards".into(), json!(remembered));
        obj.insert("masteredPoints".into(), json!(st.mastered_points));
        obj.insert("examOverrides".into(), json!(st.exam_overrides));
        if st.exam_dates.is_empty() && !st.exam_overrides.is_empty() {
            obj.insert("examDates".into(), json!(st.exam_overrides));
        } else {
            obj.insert("examDates".into(), json!(st.exam_dates));
        }
    }
    v
}

fn wrong_view(qid: &str, rec: &WrongRec) -> Value {
    let q = find_question(qid);
    let question = if let Some(s) = &rec.snapshot { Some(s) } else { q };
    let rec_val = serde_json::to_value(rec).unwrap_or_else(|_| json!({}));
    let mut out = serde_json::to_value(rec).unwrap_or_else(|_| json!({}));
    if let Some(obj) = out.as_object_mut() {
        obj.insert("qid".into(), json!(qid));
        obj.insert("questionId".into(), json!(qid));
        obj.insert("record".into(), rec_val);
        obj.insert("due".into(), json!(!rec.mastered && rec.due_at <= now_ms()));
        obj.insert("subjectId".into(), json!(rec.subject_id.clone().or_else(|| q.and_then(|x| x.get("ch").and_then(|c| c.as_str())).map(|x| chapter_subject(Some(x)))).unwrap_or_default()));
        if let Some(s) = question {
            for key in ["stem", "opts", "ans", "ansText", "exp", "images", "type", "source", "ch"] {
                if let Some(val) = s.get(key) {
                    obj.entry(key).or_insert_with(|| val.clone());
                }
            }
            obj.insert("question".into(), s.clone());
        }
        if let Some(snap) = &rec.snapshot {
            obj.insert("snapshot".into(), snap.clone());
        }
    }
    out
}

fn overview(st: &StateData) -> Value {
    let bank = bank_value();
    let now = now_ms();
    let subjects = bank.get("subjects").and_then(|x| x.as_array()).cloned().unwrap_or_default();
    let chapters = bank.get("chapters").and_then(|x| x.as_array()).cloned().unwrap_or_default();
    let questions = bank.get("questions").and_then(|x| x.as_array()).cloned().unwrap_or_default();
    let mastered: BTreeSet<String> = st.mastered_points.iter().cloned().collect();
    let remembered: BTreeSet<String> = st.cards.iter().filter(|(_, &v)| v > 0).map(|(k, _)| k.clone()).collect();
    let mut out_subjects = Vec::new();
    let mut totals = json!({"pointsTotal":0,"pointsMastered":0,"formulasTotal":0,"formulasRemembered":0,"qTotal":0,"answered":0,"correctDistinct":0,"wrongActive":0,"wrongDue":0});
    for sub in &subjects {
        let sid = sub.get("id").and_then(|x| x.as_str()).unwrap_or("");
        let s_chapters: Vec<Value> = chapters.iter().filter(|c| c.get("subject").and_then(|x| x.as_str()) == Some(sid)).cloned().collect();
        let mut points_total = 0u64; let mut points_mastered = 0u64; let mut formulas_total = 0u64; let mut formulas_remembered = 0u64;
        let mut ch_stats = Vec::new();
        for c in &s_chapters {
            let cid = c.get("id").and_then(|x| x.as_str()).unwrap_or("");
            let pts = c.get("points").and_then(|x| x.as_array()).cloned().unwrap_or_default();
            let forms = c.get("formulas").and_then(|x| x.as_array()).cloned().unwrap_or_default();
            let cp_m = pts.iter().filter(|p| p.get("id").and_then(|x| x.as_str()).map(|id| mastered.contains(id)).unwrap_or(false)).count() as u64;
            points_total += pts.len() as u64; points_mastered += cp_m;
            formulas_total += forms.len() as u64;
            formulas_remembered += forms.iter().filter(|f| f.get("id").and_then(|x| x.as_str()).map(|id| remembered.contains(id)).unwrap_or(false)).count() as u64;
            ch_stats.push(json!({"id":cid,"name":c.get("name"),"pointsTotal":pts.len(),"pointsMastered":cp_m}));
        }
        let qids: Vec<String> = questions.iter().filter(|q| chapter_subject(q.get("ch").and_then(|x| x.as_str())) == sid).filter_map(|q| q.get("id").and_then(|x| x.as_str()).map(String::from)).collect();
        let answered_count = qids.iter().filter(|id| st.answered.get(*id).map(|a| a.total > 0 || a.right > 0 || a.wrong > 0).unwrap_or(false)).count();
        let correct_distinct = qids.iter().filter(|id| st.answered.get(*id).map(|a| a.right > 0 && a.right > a.wrong).unwrap_or(false)).count();
        let wrong_active = st.wrong.values().filter(|w| !w.mastered && w.subject_id.clone().or_else(|| find_question(&w.qid).and_then(|q| q.get("ch").and_then(|x| x.as_str())).map(|x| chapter_subject(Some(x)))).as_deref() == Some(sid)).count();
        let wrong_due = st.wrong.values().filter(|w| !w.mastered && w.due_at <= now && w.subject_id.clone().or_else(|| find_question(&w.qid).and_then(|q| q.get("ch").and_then(|x| x.as_str())).map(|x| chapter_subject(Some(x)))).as_deref() == Some(sid)).count();
        let date = st.exam_dates.get(sid).or_else(|| st.exam_overrides.get(sid)).cloned().or_else(|| sub.get("exam").and_then(|x| x.as_str()).map(String::from)).unwrap_or_default();
        let days = days_until(&date);
        let item = json!({
            "id":sid,"name":sub.get("name"),"color":sub.get("color"),"examDate":date,"daysLeft":days,
            "pointsTotal":points_total,"pointsMastered":points_mastered,
            "masteredPct": if points_total>0 { points_mastered*100/points_total } else {0},
            "formulasTotal":formulas_total,"formulasRemembered":formulas_remembered,
            "qTotal":qids.len(),"answered":answered_count,"correctDistinct":correct_distinct,
            "accuracyPct": if answered_count>0 { correct_distinct*100/answered_count } else {0},
            "wrongActive":wrong_active,"wrongDue":wrong_due,"chapters":ch_stats
        });
        for key in ["pointsTotal","pointsMastered","formulasTotal","formulasRemembered","qTotal","answered","correctDistinct","wrongActive","wrongDue"] {
            let cur = totals.get(key).and_then(|x| x.as_u64()).unwrap_or(0) + item.get(key).and_then(|x| x.as_u64()).unwrap_or(0);
            totals[key] = json!(cur);
        }
        out_subjects.push(item);
    }
    let pt = totals.get("pointsTotal").and_then(|x| x.as_u64()).unwrap_or(0);
    let pm = totals.get("pointsMastered").and_then(|x| x.as_u64()).unwrap_or(0);
    let ans = totals.get("answered").and_then(|x| x.as_u64()).unwrap_or(0);
    let cd = totals.get("correctDistinct").and_then(|x| x.as_u64()).unwrap_or(0);
    totals["masteredPct"] = json!(if pt > 0 { pm * 100 / pt } else { 0 });
    totals["accuracyPct"] = json!(if ans > 0 { cd * 100 / ans } else { 0 });
    let exam_dates = if st.exam_dates.is_empty() { &st.exam_overrides } else { &st.exam_dates };
    json!({
        "generatedAt": crate::storage::now_iso(),
        "subjects": out_subjects,
        "totals": totals,
        "examDates": exam_dates,
        "wrong": {
            "active": st.wrong.values().filter(|w| !w.mastered).count(),
            "due": st.wrong.values().filter(|w| !w.mastered && w.due_at <= now).count(),
            "total": st.wrong.len()
        }
    })
}

fn days_until(date: &str) -> i64 {
    if date.trim().is_empty() {
        return 0;
    }
    let today = chrono::Local::now().date_naive();
    if let Ok(d) = chrono::NaiveDate::parse_from_str(date.get(0..10).unwrap_or(date), "%Y-%m-%d") {
        (d - today).num_days()
    } else {
        0
    }
}

fn bootstrap_value(st: &StateData) -> Value {
    let view = state_view(st);
    let settings = st.settings.clone();
    json!({
        "ok": true,
        "bank": bank_value(),
        "state": view,
        "settings": settings,
        "overview": overview(st),
        "loadInfo": {"schemaVersion": st.schema_version, "migrated": false}
    })
}

fn record_answer(data: &mut StateData, qid: &str, correct: bool) {
    let now = now_ms();
    let a = data.answered.entry(qid.to_string()).or_default();
    if correct { a.right += 1; } else { a.wrong += 1; }
    a.total = a.right + a.wrong;
    a.updated_at = now;
}

fn record_wrong(data: &mut StateData, qid: &str, subject_id: Option<String>, chapter_id: Option<String>, snapshot: Option<Value>) {
    let now = now_ms();
    let rec = data.wrong.entry(qid.to_string()).or_insert_with(|| WrongRec {
        qid: qid.to_string(),
        subject_id: subject_id.clone(),
        chapter_id: chapter_id.clone(),
        snapshot: snapshot.clone(),
        ..Default::default()
    });
    if rec.subject_id.is_none() { rec.subject_id = subject_id; }
    if rec.chapter_id.is_none() { rec.chapter_id = chapter_id; }
    if rec.snapshot.is_none() { rec.snapshot = snapshot; }
    rec.count += 1;
    rec.streak = 0;
    rec.last_wrong_at = now;
    rec.due_at = next_due(now, 0);
    rec.mastered = false;
    rec.updated_at = now;
}

#[tauri::command(rename_all = "snake_case")]
pub fn study_bootstrap(state: State<'_, StudyState>) -> Result<Value, String> {
    let inner = state.lock();
    Ok(bootstrap_value(&inner))
}

#[tauri::command(rename_all = "snake_case")]
pub fn study_answer(state: State<'_, StudyState>, question_id: String, answer: Value, self_correct: Option<bool>) -> Result<Value, String> {
    let q = find_question(&question_id).ok_or_else(|| "题库里没有这道题".to_string())?.clone();
    let ty = q.get("type").and_then(|x| x.as_str()).unwrap_or("");
    let answer_text = answer.as_str().map(String::from).unwrap_or_else(|| if let Some(n) = answer.as_i64() { n.to_string() } else { answer.to_string() });
    let mut data = state.lock();
    let correct_answer = answer_display(&q);
    let explanation = q.get("exp").and_then(|x| x.as_str()).unwrap_or("").to_string();
    if ty == "short" && self_correct.is_none() {
        return Ok(json!({"ok":true,"needsSelfReview":true,"recorded":false,"needsSelf":true,"needs_self":true,"correct_answer":correct_answer,"correctAnswer":correct_answer,"explanation":explanation,"analysis":explanation,"exp":explanation,"question":q}));
    }
    let correct = if ty == "short" { self_correct.unwrap_or(false) } else { question_correct(&q, &answer_text) };
    record_answer(&mut data, &question_id, correct);
    let mut wrong_added = false;
    if !correct {
        let subj = chapter_subject(q.get("ch").and_then(|x| x.as_str()));
        let ch = q.get("ch").and_then(|x| x.as_str()).map(String::from);
        record_wrong(&mut data, &question_id, if subj.is_empty() { None } else { Some(subj) }, ch, None);
        wrong_added = true;
    }
    state.save(&data)?;
    let answered_val = data.answered.get(&question_id).map(|a| serde_json::to_value(a).unwrap_or(Value::Null)).unwrap_or(Value::Null);
    let wrong_record = data.wrong.get(&question_id).map(|r| wrong_view(&question_id, r)).unwrap_or(Value::Null);
    let qtype = ty.to_string();
    let correct_option = match qtype.as_str() {
        "choice" => q.get("ans").cloned().unwrap_or(Value::Null),
        "tf" => q.get("ansText").and_then(|x| x.as_str()).and_then(to_bool_user).map(|b| json!(b)).unwrap_or(Value::Null),
        _ => Value::Null,
    };
    let correct_option_letter = match qtype.as_str() {
        "choice" => q.get("ans").and_then(|x| x.as_i64()).filter(|n| *n >= 0).map(|n| ((b'A' + n as u8) as char).to_string()).map(Value::String).unwrap_or(Value::Null),
        _ => Value::Null,
    };
    let mut result = json!({
        "ok": true, "correct": correct, "correct_answer": correct_answer, "correctAnswer": correct_answer,
        "explanation": explanation, "analysis": explanation, "exp": explanation,
        "wrong_added": wrong_added, "stats": overview(&data), "overview": overview(&data), "state": state_view(&data),
        "correctIndex": q.get("ans").cloned().unwrap_or(Value::Null),
        "correctOption": correct_option, "correctOptionLetter": correct_option_letter,
        "needsSelfReview": false, "recorded": true, "answered": answered_val, "wrongRecord": wrong_record
    });
    if let Some(obj) = result.as_object_mut() {
        obj.insert("question".into(), q);
    }
    Ok(result)
}

#[tauri::command(rename_all = "snake_case")]
pub fn study_wrongbook(state: State<'_, StudyState>, subject_id: Option<String>, chapter_id: Option<String>, include_mastered: Option<bool>) -> Result<Value, String> {
    let data = state.lock();
    let now = now_ms();
    let mut items: Vec<Value> = Vec::new();
    for (qid, rec) in &data.wrong {
        let view = wrong_view(qid, rec);
        if let Some(sid) = &subject_id {
            if view.get("subjectId").and_then(|x| x.as_str()) != Some(sid.as_str()) { continue; }
        }
        if let Some(cid) = &chapter_id {
            let c = view.get("chapterId").and_then(|x| x.as_str()).or_else(|| view.get("ch").and_then(|x| x.as_str()));
            if c != Some(cid.as_str()) { continue; }
        }
        if include_mastered.unwrap_or(true) == false && rec.mastered { continue; }
        items.push(view);
    }
    items.sort_by_key(|v| v.get("dueAt").and_then(|x| x.as_u64()).unwrap_or(0));
    let total = items.len();
    let active = items.iter().filter(|v| v.get("mastered").and_then(|x| x.as_bool()) != Some(true)).count();
    let due = items.iter().filter(|v| v.get("mastered").and_then(|x| x.as_bool()) != Some(true) && (v.get("due").and_then(|x| x.as_bool()).unwrap_or(false) || v.get("dueAt").and_then(|x| x.as_u64()).unwrap_or(0) <= now)).count();
    Ok(json!({"ok":true,"items":items,"count":total,"active":active,"due":due,"activeCount":active,"dueCount":due}))
}

#[tauri::command(rename_all = "snake_case")]
pub fn study_review_wrong(state: State<'_, StudyState>, question_id: String, correct: bool) -> Result<Value, String> {
    let mut data = state.lock();
    let now = now_ms();
    let (view, graduated) = {
        let rec = data.wrong.get_mut(&question_id).ok_or_else(|| "错题本里没有这道题".to_string())?;
        if correct {
            rec.streak += 1;
            if rec.streak >= GRADUATE_STREAK { rec.mastered = true; }
            let base = if rec.last_wrong_at > 0 { rec.last_wrong_at } else { now };
            rec.due_at = next_due(base, rec.streak);
            rec.updated_at = now;
        } else {
            rec.count += 1;
            rec.streak = 0;
            rec.last_wrong_at = now;
            rec.due_at = next_due(now, 0);
            rec.mastered = false;
            rec.updated_at = now;
        }
        (wrong_view(&question_id, rec), rec.mastered)
    };
    if correct {
        let a = data.answered.entry(question_id.clone()).or_default();
        a.right += 1; a.total = a.right + a.wrong; a.updated_at = now;
    }
    state.save(&data)?;
    let wrong_record = data.wrong.get(&question_id).map(|r| wrong_view(&question_id, r)).unwrap_or(Value::Null);
    Ok(json!({"ok":true,"wrong":view,"wrongRecord":wrong_record,"graduated":graduated,"stats":overview(&data),"overview":overview(&data),"state":state_view(&data)}))
}

#[tauri::command(rename_all = "snake_case")]
pub fn study_mark_mastered(state: State<'_, StudyState>, point_id: String, mastered: bool) -> Result<Value, String> {
    let mut data = state.lock();
    if mastered {
        if !data.mastered_points.contains(&point_id) { data.mastered_points.push(point_id); }
    } else {
        data.mastered_points.retain(|x| x != &point_id);
    }
    state.save(&data)?;
    Ok(json!({"ok":true,"mastered":mastered,"state":state_view(&data),"overview":overview(&data)}))
}

#[tauri::command(rename_all = "snake_case")]
pub fn study_mark_wrong_mastered(state: State<'_, StudyState>, question_id: String, mastered: bool) -> Result<Value, String> {
    let mut data = state.lock();
    let now = now_ms();
    let rec = data.wrong.get_mut(&question_id).ok_or_else(|| "错题本里没有这道题".to_string())?;
    rec.mastered = mastered;
    rec.updated_at = now;
    if !mastered { rec.due_at = now; }
    let view = wrong_view(&question_id, rec);
    state.save(&data)?;
    let wrong_record = data.wrong.get(&question_id).map(|r| wrong_view(&question_id, r)).unwrap_or(Value::Null);
    Ok(json!({"ok":true,"wrong":view,"wrongRecord":wrong_record,"mastered":mastered,"state":state_view(&data),"overview":overview(&data)}))
}

#[tauri::command(rename_all = "snake_case")]
pub fn study_card_review(state: State<'_, StudyState>, card_id: String, remembered: bool) -> Result<Value, String> {
    let mut data = state.lock();
    let prev = *data.cards.get(&card_id).unwrap_or(&0);
    let next = if remembered { prev + 1 } else { 0 };
    data.cards.insert(card_id.clone(), next);
    state.save(&data)?;
    Ok(json!({"ok":true,"remembered":remembered,"isRemembered":remembered && next > 0,"count":next,"state":state_view(&data),"overview":overview(&data)}))
}

#[tauri::command(rename_all = "snake_case")]
pub fn study_update_settings(state: State<'_, StudyState>, patch: Value) -> Result<Value, String> {
    let mut data = state.lock();
    if let (Some(sid), Some(date)) = (
        patch.get("subject_id").or_else(|| patch.get("subjectId")).and_then(|x| x.as_str()),
        patch.get("exam_date").or_else(|| patch.get("examDate")).and_then(|x| x.as_str()),
    ) {
        if date.trim().is_empty() {
            data.exam_dates.remove(sid);
            data.exam_overrides.remove(sid);
        } else {
            data.exam_dates.insert(sid.to_string(), date.to_string());
            data.exam_overrides.insert(sid.to_string(), date.to_string());
        }
    }
    let mut dates: Option<Map<String, Value>> = None;
    for key in ["exam_dates", "examDates"] {
        if let Some(obj) = patch.get(key).and_then(|x| x.as_object()) {
            dates = Some(obj.clone());
            break;
        }
    }
    if let Some(obj) = dates {
        for (sid, val) in obj {
            if let Some(s) = val.as_str() {
                if s.trim().is_empty() {
                    data.exam_dates.remove(sid.as_str());
                    data.exam_overrides.remove(sid.as_str());
                } else {
                    data.exam_dates.insert(sid.clone(), s.to_string());
                    data.exam_overrides.insert(sid.clone(), s.to_string());
                }
                if sid == "general" || sid == "all" {
                    if let Some(exam) = data.extra.get_mut("settings").and_then(|x| x.as_object_mut()) {
                        exam.insert("generalExamDate".into(), json!(s));
                    }
                    data.settings.insert("generalExamDate".into(), json!(s));
                }
            }
        }
    } else if let Some(obj) = patch.as_object() {
        for (k, v) in obj {
            if k == "exam_dates" || k == "examDates" { continue; }
            if k.contains('-') && v.as_str().map(|s| s.len() >= 10).unwrap_or(false) {
                if let Some(s) = v.as_str() {
                    data.exam_dates.insert(k.clone(), s.to_string());
                    data.exam_overrides.insert(k.clone(), s.to_string());
                }
            } else {
                data.settings.insert(k.clone(), v.clone());
            }
        }
    }
    state.save(&data)?;
    Ok(json!({"ok":true,"state":state_view(&data),"settings":data.settings,"overview":overview(&data)}))
}

#[tauri::command(rename_all = "snake_case")]
pub fn study_add_to_wrongbook(state: State<'_, StudyState>, question_id: String) -> Result<Value, String> {
    let q = find_question(&question_id).ok_or_else(|| "题库里没有这道题".to_string())?.clone();
    let subj = chapter_subject(q.get("ch").and_then(|x| x.as_str()));
    let ch = q.get("ch").and_then(|x| x.as_str()).map(String::from);
    let mut data = state.lock();
    let now = now_ms();
    let rec = data.wrong.entry(question_id.clone()).or_insert_with(|| WrongRec {
        qid: question_id.clone(), subject_id: if subj.is_empty() { None } else { Some(subj.clone()) }, chapter_id: ch.clone(), snapshot: None, ..Default::default()
    });
    if rec.count == 0 { rec.count = 1; }
    rec.streak = 0;
    rec.last_wrong_at = now;
    rec.due_at = next_due(now, 0);
    rec.mastered = false;
    rec.updated_at = now;
    let view = wrong_view(&question_id, rec);
    state.save(&data)?;
    Ok(json!({"ok":true,"wrong":view,"id":question_id,"state":state_view(&data),"overview":overview(&data)}))
}

#[tauri::command(rename_all = "snake_case")]
pub fn study_add_snapshot(state: State<'_, StudyState>, payload: Value) -> Result<Value, String> {
    let mut data = state.lock();
    let now = now_ms();
    let qid = payload.get("questionId").or_else(|| payload.get("qid")).or_else(|| payload.get("id")).and_then(|x| x.as_str()).map(String::from)
        .unwrap_or_else(|| format!("sy-{}", uuid::Uuid::new_v4().simple()));
    let subject = payload.get("subject").or_else(|| payload.get("subject_id")).or_else(|| payload.get("subjectId")).and_then(|x| x.as_str()).unwrap_or("m").to_string();
    let chapter = payload.get("chapterId").or_else(|| payload.get("chapter_id")).or_else(|| payload.get("ch")).and_then(|x| x.as_str()).unwrap_or("sy").to_string();
    let base = if let Some(q) = payload.get("question") { q.clone() } else { payload.clone() };
    let mut snapshot = Map::new();
    snapshot.insert("id".into(), json!(qid));
    snapshot.insert("source".into(), json!("shuyuan"));
    snapshot.insert("subjectId".into(), json!(subject));
    snapshot.insert("ch".into(), json!(chapter));
    for (to, froms) in [
        ("stem", vec!["stem", "title", "content"]),
        ("opts", vec!["opts", "options"]),
        ("ans", vec!["ans", "correct"]),
        ("ansText", vec!["ansText", "answer", "correctAnswer", "answerText"]),
        ("exp", vec!["exp", "analysis", "explanation"]),
        ("type", vec!["type", "questionType"]),
        ("images", vec!["images"]),
    ] {
        for from in froms {
            if let Some(v) = base.get(from) {
                if !v.is_null() { snapshot.insert(to.into(), v.clone()); break; }
            }
        }
    }
    snapshot.insert("raw".into(), payload.clone());
    let snapshot_v = Value::Object(snapshot);
    let rec = data.wrong.entry(qid.clone()).or_insert_with(|| WrongRec {
        qid: qid.clone(), subject_id: Some(subject.clone()), chapter_id: Some(chapter.clone()), snapshot: Some(snapshot_v.clone()), ..Default::default()
    });
    rec.subject_id = Some(subject);
    rec.chapter_id = Some(chapter);
    if rec.snapshot.is_none() { rec.snapshot = Some(snapshot_v.clone()); }
    if rec.count == 0 { rec.count = 1; }
    rec.streak = 0;
    rec.last_wrong_at = now;
    rec.due_at = next_due(now, 0);
    rec.mastered = false;
    rec.updated_at = now;
    let view = wrong_view(&qid, rec);
    state.save(&data)?;
    Ok(json!({"ok":true,"id":qid,"wrong":view,"state":state_view(&data),"overview":overview(&data)}))
}

#[allow(dead_code)]
fn _sync_marker() {}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("fr-study-test-{name}-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn judge_rules_match_legacy() {
        let bank = bank_value();
        let qs = bank["questions"].as_array().unwrap();
        let choice = qs.iter().find(|q| q["type"] == "choice").unwrap();
        let ans_idx = choice["ans"].as_i64().unwrap();
        let letter = ((b'A' + ans_idx as u8) as char).to_string();
        assert!(question_correct(choice, &letter));
        assert!(question_correct(choice, &(ans_idx + 1).to_string()));
        assert!(!question_correct(choice, ""));
        let tf = qs.iter().find(|q| q["type"] == "tf").unwrap();
        assert!(question_correct(tf, "对") == (tf["ansText"].as_str().unwrap_or("").contains('对')));
        let blank = qs.iter().find(|q| q["type"] == "blank" && q.get("ansText").is_some()).unwrap();
        let alt = blank["ansText"].as_str().unwrap().split('|').next().unwrap().to_string();
        assert!(question_correct(blank, &format!(" {} ", alt)));
        let short = qs.iter().find(|q| q["type"] == "short").unwrap();
        assert!(!question_correct(short, "anything"));
    }

    #[test]
    fn normalize_and_srs() {
        assert_eq!(normalize_text(" Ａ B\t\n"), "ab");
        assert_eq!(to_bool_user("正确"), Some(true));
        assert_eq!(to_bool_user("×"), Some(false));
        assert_eq!(next_due(1_000, 0), 1_000 + DAY_MS);
        assert_eq!(next_due(1_000, 1), 1_000 + 2 * DAY_MS);
        assert_eq!(next_due(1_000, 4), 1_000 + 15 * DAY_MS);
        assert_eq!(next_due(1_000, 9), 1_000 + 15 * DAY_MS);
    }

    #[test]
    fn migrates_legacy_progress_and_wrongbook_and_keeps_source() {
        let dir = tmp_dir("legacy");
        fs::write(dir.join("progress.json"), r#"{
            "mastered":["m1-p1","m1-p2"],
            "cards":{"m1-f1":2.0},
            "answered":{"m1-q1":[2.0,1.0]},
            "exams":{"m":"2026-12-30"},
            "unknownTop":"keep"
        }"#).unwrap();
        fs::write(dir.join("wrongbook.json"), r#"{
            "m1-q1":{"count":2.0,"streak":1.0,"lastWrongAt":1700000000000.0,"dueAt":1700086400000.0,"mastered":false}
        }"#).unwrap();
        let state = StudyState::new(&dir).unwrap();
        let v = state.get_view();
        assert_eq!(v["masteredPoints"].as_array().unwrap().len(), 2);
        assert_eq!(v["rememberedCards"][0], "m1-f1");
        assert_eq!(v["answered"]["m1-q1"]["right"], 2);
        assert_eq!(v["wrong"]["m1-q1"]["count"], 2);
        assert_eq!(v["examDates"]["m"], "2026-12-30");
        assert_eq!(v["schemaVersion"], 2);
        assert!(dir.join("progress.json").exists());
        let ov = overview(&state.lock());
        assert_eq!(ov["subjects"].as_array().unwrap().len(), 5);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn state_roundtrip_and_snapshot_view() {
        let dir = tmp_dir("roundtrip");
        let state = StudyState::new(&dir).unwrap();
        {
            let mut d = state.lock();
            d.mastered_points.push("p1".into());
            d.cards.insert("f1".into(), 3);
            record_answer(&mut d, "m1-q1", true);
            record_wrong(&mut d, "sy-test", Some("m".into()), Some("sy".into()), Some(json!({
                "id":"sy-test","source":"shuyuan","subjectId":"m","stem":"测试题干 $x^2$","answer":"42","exp":"解析"
            })));
            state.save(&d).unwrap();
        }
        let state2 = StudyState::new(&dir).unwrap();
        let v = state2.get_view();
        assert_eq!(v["masteredPoints"][0], "p1");
        assert_eq!(v["rememberedCards"][0], "f1");
        assert_eq!(v["wrong"]["sy-test"]["subjectId"], "m");
        let wb = {
            let d = state2.lock();
            let rec = d.wrong.get("sy-test").unwrap();
            wrong_view("sy-test", rec)
        };
        assert_eq!(wb["source"], "shuyuan");
        assert_eq!(wb["question"]["answer"], "42");
        assert_eq!(wb["stem"], "测试题干 $x^2$");
        let _ = fs::remove_dir_all(&dir);
    }
}
