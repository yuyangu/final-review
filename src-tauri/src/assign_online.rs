//! 在线学习系统接入：平台注册表与实验性只读连接器。
//! 所有请求仅在用户主动点击时发出，Cookie 只用于当次请求，不写入磁盘。

use crate::assign_parse::{html_to_text, parse_remote_body, questions_from_json};
use regex::Regex;
use serde_json::{json, Map, Value};
use std::collections::HashSet;
use std::time::Duration;

const UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

pub fn platforms() -> Value {
    json!([
        {
            "id": "yuketang",
            "name": "雨课堂",
            "status": "experimental",
            "statusLabel": "实验性接入",
            "domains": ["yuketang.cn"],
            "desc": "支持粘贴网页 Cookie：可读取课程与作业目录，或抓取作业/试卷页面。学校专属域名可在“服务器域名”里填写。",
            "steps": ["浏览器登录雨课堂网页版", "F12 → 网络，任选一个请求复制 Cookie 请求头", "留空链接点“读取课程”，或粘贴作业/试卷页面链接直接抓题"],
            "cookieHint": "粘贴 Cookie 请求头的值（如 csrftoken=...; sessionid=...）",
            "urlHint": "可选：作业/试卷页面链接（https://www.yuketang.cn/...）"
        },
        {
            "id": "chaoxing",
            "name": "学习通",
            "status": "experimental",
            "statusLabel": "实验性接入",
            "domains": ["chaoxing.com"],
            "desc": "支持粘贴网页 Cookie：读取课程列表，或抓取学习通作业页面的题面。学习通部分页面需要登录后动态加载，建议同时使用“网页抓包 HAR / 粘贴题面”。",
            "steps": ["浏览器登录学习通网页版", "F12 → 网络，复制任一 mooc1.chaoxing.com 请求的 Cookie", "留空链接点“读取课程”，或粘贴作业页面链接直接抓题"],
            "cookieHint": "粘贴 Cookie 请求头的值（含 _uid、_d、uf 等）",
            "urlHint": "可选：作业页面链接（https://mooc1.chaoxing.com/mooc2/work/view?...）"
        },
        {
            "id": "unipus",
            "name": "U校园",
            "status": "snapshot",
            "statusLabel": "页面抓取 / 快照",
            "domains": ["unipus.cn"],
            "desc": "U校园接口带动态签名，暂不模拟登录流程。粘贴已登录课程的作业页面链接与 Cookie 抓取页面文字；页面为动态渲染时，请用浏览器复制题面或导出 HAR。",
            "steps": ["浏览器登录 U校园并打开作业页面", "F12 → 网络，复制请求 Cookie", "粘贴作业页面链接后点“抓取页面”，无结果时改用“粘贴文本”"],
            "cookieHint": "粘贴 Cookie 请求头的值",
            "urlHint": "作业页面链接（https://ucontent.unipus.cn/...）"
        },
        {
            "id": "zhihuishu",
            "name": "知到",
            "status": "snapshot",
            "statusLabel": "页面抓取 / 快照",
            "domains": ["zhihuishu.com"],
            "desc": "知到章节测验/作业接口因校而异，暂不模拟整套账号协议。粘贴作业页面链接与 Cookie 尝试抓取；动态页面请用“粘贴文本”或 HAR 抓包导入。",
            "steps": ["浏览器登录知到并打开作业/章节测验页面", "F12 → 网络，复制请求 Cookie", "粘贴页面链接后点“抓取页面”，无结果时改用“粘贴文本”"],
            "cookieHint": "粘贴 Cookie 请求头的值",
            "urlHint": "作业页面链接（https://hike.zhihuishu.com/... 或 studyh5.zhihuishu.com/...）"
        },
        {
            "id": "coursegrading",
            "name": "CourseGrading",
            "status": "unsupported",
            "statusLabel": "暂不支持",
            "domains": [],
            "desc": "CourseGrading 是学校内网的 C 语言程序设计学习系统，暂不支持直接接入。可把老师发的作业文档、题面文本或截图 OCR 后的文字用本地文件 / 粘贴方式导入。",
            "steps": ["使用“本地文件”导入老师下发的 docx / PDF 作业", "或把题面复制到“粘贴文本”", "导入后可正常刷题、判分并加入期末错题本"],
            "cookieHint": "",
            "urlHint": ""
        }
    ])
}

pub fn host_allowed(platform: &str, host: &str) -> bool {
    let h = host.to_ascii_lowercase();
    if h.is_empty() || h.contains('/') || h.contains(' ') { return false; }
    match platform {
        "yuketang" => h == "yuketang.cn" || h.ends_with(".yuketang.cn"),
        "chaoxing" => h == "chaoxing.com" || h.ends_with(".chaoxing.com"),
        "unipus" => h == "unipus.cn" || h.ends_with(".unipus.cn"),
        "zhihuishu" => h == "zhihuishu.com" || h.ends_with(".zhihuishu.com"),
        _ => false,
    }
}

fn normalize_host(platform: &str, host: &str) -> Result<String, String> {
    let h = host.trim().trim_start_matches("https://").trim_start_matches("http://").trim_end_matches('/').split('/').next().unwrap_or("").to_ascii_lowercase();
    let default = match platform {
        "yuketang" => "www.yuketang.cn",
        "chaoxing" => "mooc1.chaoxing.com",
        "unipus" => "ucontent.unipus.cn",
        "zhihuishu" => "hike.zhihuishu.com",
        _ => return Err("该平台暂不支持在线接入".into()),
    };
    let h = if h.is_empty() { default.to_string() } else { h };
    if !host_allowed(platform, &h) {
        return Err(format!("服务器域名不在该平台允许范围内：{h}"));
    }
    Ok(h)
}

struct Http {
    client: reqwest::Client,
    cookie: String,
    platform: String,
    base: String,
}

impl Http {
    fn new(platform: &str, cookie: &str, host: &str) -> Result<Self, String> {
        let cookie = cookie.trim().trim_start_matches("Cookie:").trim_start_matches("cookie:").trim().to_string();
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(20))
            .redirect(reqwest::redirect::Policy::limited(6))
            .build()
            .map_err(|e| format!("初始化网络客户端失败: {e}"))?;
        let base = match platform {
            "yuketang" => format!("https://{}", normalize_host(platform, host)?),
            _ => format!("https://{}", normalize_host(platform, host)?),
        };
        Ok(Self { client, cookie, platform: platform.to_string(), base })
    }

    async fn get(&self, url: &str) -> Result<(u16, String, String), String> {
        let referer = match self.platform.as_str() {
            "yuketang" => format!("{}/web", self.base),
            "chaoxing" => "https://mooc1.chaoxing.com/".to_string(),
            "unipus" => "https://ucontent.unipus.cn/".to_string(),
            "zhihuishu" => "https://hike.zhihuishu.com/".to_string(),
            _ => self.base.clone(),
        };
        let mut req = self.client
            .get(url)
            .header("User-Agent", UA)
            .header("Accept", "application/json, text/html, application/xhtml+xml, */*")
            .header("Accept-Language", "zh-CN,zh;q=0.9,en;q=0.6")
            .header("Referer", referer);
        if !self.cookie.is_empty() { req = req.header("Cookie", &self.cookie); }
        if self.platform == "yuketang" { req = req.header("xtbz", "ykt"); }
        let resp = req.send().await.map_err(|e| format!("网络请求失败：{}", reqwest_error(&e)))?;
        let status = resp.status().as_u16();
        let final_url = resp.url().to_string();
        // 限制单次响应体积，避免误拉大文件
        let bytes = resp.bytes().await.map_err(|e| format!("读取响应失败：{}", reqwest_error(&e)))?;
        if bytes.len() > 12 * 1024 * 1024 {
            return Err("平台返回内容超过 12MB，已停止读取".into());
        }
        let text = String::from_utf8_lossy(&bytes).to_string();
        Ok((status, final_url, text))
    }
}

fn reqwest_error(e: &reqwest::Error) -> String {
    if e.is_timeout() { "请求超时，请检查网络或稍后重试".into() }
    else if e.is_connect() { "无法连接平台服务器（可能需要校园网或代理）".into() }
    else if e.is_redirect() { "重定向次数过多".into() }
    else { e.to_string() }
}

pub(crate) fn parse_json_text(text: &str) -> Option<Value> {
    let t = text.trim();
    if t.starts_with('{') || t.starts_with('[') { return serde_json::from_str::<Value>(t).ok(); }
    None
}

pub(crate) fn response_message(v: &Value, text: &str) -> String {
    if let Some(m) = v.get("msg").or_else(|| v.get("message")).or_else(|| v.get("error")).and_then(|x| x.as_str()) {
        if !m.trim().is_empty() { return m.trim().to_string(); }
    }
    let plain = html_to_text(text);
    plain.chars().take(80).collect::<String>().replace('\n', " ")
}

#[derive(Default)]
pub(crate) struct CourseAcc {
    pub(crate) courses: Vec<Value>,
    seen: HashSet<String>,
}

impl CourseAcc {
    pub(crate) fn push(&mut self, id: String, name: String, extra: Value) {
        if id.is_empty() || name.is_empty() || self.seen.contains(&id) { return; }
        self.seen.insert(id.clone());
        let mut obj = Map::new();
        obj.insert("id".into(), json!(id));
        obj.insert("name".into(), json!(name.chars().take(120).collect::<String>()));
        if let Some(m) = extra.as_object() {
            for (k, v) in m { obj.insert(k.clone(), v.clone()); }
        }
        self.courses.push(Value::Object(obj));
    }
}

pub(crate) fn str_of(v: Option<&Value>) -> String {
    match v {
        Some(Value::String(s)) => s.trim().to_string(),
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::Bool(b)) => b.to_string(),
        _ => String::new(),
    }
}

pub(crate) fn get_str(v: &Value, keys: &[&str]) -> String {
    for k in keys {
        if let Some(x) = v.get(*k) {
            if matches!(x, Value::String(_) | Value::Number(_) | Value::Bool(_)) {
                let s = str_of(Some(x));
                if !s.is_empty() { return s; }
            }
        }
    }
    String::new()
}

pub(crate) fn collect_yuketang_courses(v: &Value, acc: &mut CourseAcc, depth: usize) {
    if depth > 20 { return; }
    match v {
        Value::Object(m) => {
            let cid = get_str(v, &["classroom_id", "classroomId"]);
            if !cid.is_empty() {
                let name = get_str(v, &["course_name", "courseName", "name", "title"]);
                let sku = get_str(v, &["sku_id", "skuId"]);
                if !name.is_empty() {
                    acc.push(cid.clone(), name, json!({"skuId": sku, "courseId": get_str(v, &["course_id", "courseId"])}));
                }
            }
            for (_, c) in m { collect_yuketang_courses(c, acc, depth + 1); }
        }
        Value::Array(arr) => for c in arr { collect_yuketang_courses(c, acc, depth + 1); },
        _ => {}
    }
}

pub(crate) fn collect_chaoxing_courses(v: &Value, acc: &mut CourseAcc) {
    let Some(list) = v.get("channelList").and_then(|x| x.as_array()) else { return; };
    for ch in list {
        let content = ch.get("content").unwrap_or(&Value::Null);
        let course_data = content.pointer("/course/data/0");
        let course_id = str_of(course_data.and_then(|x| x.get("id")))
            .trim_empty_or(get_str(content, &["courseid", "courseId"]));
        let class_id = get_str(content, &["id", "clazzid", "classId", "clazzId"]);
        let cpi = get_str(content, &["cpi"]);
        let name = str_of(course_data.and_then(|x| x.get("title")))
            .trim_empty_or(get_str(content, &["name", "title", "courseName"]));
        if course_id.is_empty() || class_id.is_empty() || name.is_empty() { continue; }
        acc.push(format!("{course_id}|{class_id}|{cpi}"), name, json!({"courseId": course_id, "classId": class_id, "cpi": cpi}));
    }
}

trait TrimEmptyOr {
    fn trim_empty_or(self, other: String) -> String;
}
impl TrimEmptyOr for String {
    fn trim_empty_or(self, other: String) -> String {
        if self.trim().is_empty() { other } else { self }
    }
}

fn collect_remote_items(v: &Value, out: &mut Vec<Value>, seen: &mut HashSet<String>, depth: usize) {
    if depth > 22 || out.len() >= 80 { return; }
    match v {
        Value::Object(m) => {
            let title = get_str(v, &["title", "name", "card_title", "cardTitle", "homework_title", "homeworkTitle", "workName", "examName"]);
            let id = get_str(v, &["card_id", "cardId", "leaf_id", "leafId", "workId", "work_id", "homework_id", "homeworkId", "id"]);
            let looks_like_work = m.contains_key("card_id") || m.contains_key("cardId") || m.contains_key("leaf_id") || m.contains_key("leafId")
                || m.contains_key("workId") || m.contains_key("work_id") || m.contains_key("homework_id") || m.contains_key("homeworkId");
            let is_homework_type = str_of(m.get("type")).trim() == "7" || str_of(m.get("leaf_type")).trim() == "7";
            if !id.is_empty() && !title.is_empty() && (looks_like_work || is_homework_type) && !m.contains_key("classroom_id") && !m.contains_key("classroomId") {
                let deadline = get_str(v, &["deadline", "end_time", "endTime", "endTimeStr", "deadlineStr", "finishTime", "expireTime"]);
                let key = format!("{id}|{title}");
                if seen.insert(key) {
                    out.push(json!({"id": id, "title": title.chars().take(120).collect::<String>(), "deadline": deadline}));
                }
                return;
            }
            for (_, c) in m { collect_remote_items(c, out, seen, depth + 1); }
        }
        Value::Array(arr) => for c in arr { collect_remote_items(c, out, seen, depth + 1); },
        _ => {}
    }
}

fn collect_ids_for_keys(v: &Value, keys: &[&str], out: &mut Vec<String>, depth: usize) {
    if depth > 22 || out.len() >= 40 { return; }
    match v {
        Value::Object(m) => {
            for (k, val) in m {
                if keys.iter().any(|x| x.eq_ignore_ascii_case(k)) {
                    let s = str_of(Some(val));
                    if !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') && out.len() < 40 && !out.contains(&s) {
                        out.push(s);
                    }
                }
                collect_ids_for_keys(val, keys, out, depth + 1);
            }
        }
        Value::Array(arr) => for c in arr { collect_ids_for_keys(c, keys, out, depth + 1); },
        _ => {}
    }
}

fn html_input_value(html: &str, id: &str) -> String {
    let Ok(re_tag) = Regex::new(r"(?is)<input\b[^>]*>") else { return String::new(); };
    let needle = format!("id=\"{}\"", id);
    let needle2 = format!("id='{}'", id);
    for m in re_tag.find_iter(html) {
        let tag = m.as_str();
        if tag.contains(&needle) || tag.contains(&needle2) {
            if let Ok(re_val) = Regex::new(r#"(?is)value\s*=\s*["']([^"']*)["']"#) {
                if let Some(c) = re_val.captures(tag) {
                    return c.get(1).map(|x| x.as_str().to_string()).unwrap_or_default();
                }
            }
        }
    }
    String::new()
}

fn html_title(html: &str) -> String {
    if let Ok(re) = Regex::new(r"(?is)<title[^>]*>(.*?)</title>") {
        if let Some(c) = re.captures(html) {
            let t = html_to_text(c.get(1).map(|m| m.as_str()).unwrap_or(""));
            return t.chars().take(80).collect();
        }
    }
    String::new()
}

async fn fetch_url(http: &Http, platform: &str, raw_url: &str, host: &str) -> Result<(String, String), String> {
    let mut url = raw_url.trim().to_string();
    if url.is_empty() { return Err("缺少页面链接".into()); }
    if url.starts_with('/') {
        let base = match platform {
            "yuketang" => format!("https://{}", normalize_host(platform, host)?),
            "chaoxing" => "https://mooc1.chaoxing.com".to_string(),
            "unipus" => "https://ucontent.unipus.cn".to_string(),
            "zhihuishu" => "https://hike.zhihuishu.com".to_string(),
            _ => return Err("该平台暂不支持链接抓取".into()),
        };
        url = format!("{base}{url}");
    }
    if !url.starts_with("https://") && !url.starts_with("http://") { url = format!("https://{url}"); }
    let parsed = url::Url::parse(&url).map_err(|_| "链接格式不正确".to_string())?;
    let hostname = parsed.host_str().unwrap_or("").to_ascii_lowercase();
    let extra_ok = !host.trim().is_empty() && hostname == normalize_host(platform, host).unwrap_or_default();
    if !host_allowed(platform, &hostname) && !extra_ok {
        return Err(format!("为保护账号安全，仅支持抓取该平台域名内的链接（当前：{hostname}）"));
    }
    let (status, final_url, text) = http.get(&url).await?;
    if !(200..300).contains(&status) {
        return Err(format!("页面返回 HTTP {status}，可能登录态已失效或链接不可访问"));
    }
    Ok((final_url, text))
}

fn draft_from_questions(title: &str, course: &str, platform: &str, source: &str, format: &str, due: &str, questions: Vec<Value>, warnings: Vec<String>) -> Value {
    let mut warnings = warnings;
    if questions.is_empty() {
        warnings.push("已连接平台，但这次没有从返回内容里识别到题目。该页面可能需要 JavaScript 动态加载；请改用页面复制题面 / 导出 HAR 抓包 / 打开原页手动复制。".into());
    }
    json!({
        "title": title,
        "course": course,
        "platform": platform,
        "platformName": crate::assign_parse::platform_name(platform),
        "source": source,
        "format": format,
        "dueDate": due,
        "textLength": 0,
        "warnings": warnings,
        "questions": questions,
    })
}

async fn fetch_yuketang(http: &Http, course_id: &str) -> Result<Value, String> {
    let (status, _, text) = http.get(&format!("{}/v2/api/web/courses/list?identity=2", http.base)).await?;
    if !(200..300).contains(&status) {
        return Err(format!("雨课堂课程列表返回 HTTP {status}，Cookie 可能已失效"));
    }
    let Some(v) = parse_json_text(&text) else {
        return Err(format!("雨课堂返回的不是 JSON（可能被重定向到登录页）：{}", response_message(&Value::Null, &text)));
    };
    let code = str_of(v.get("code"));
    if !code.is_empty() && code != "0" {
        return Err(format!("雨课堂接口提示：{}", response_message(&v, &text)));
    }
    let mut acc = CourseAcc::default();
    collect_yuketang_courses(&v, &mut acc, 0);
    if acc.courses.is_empty() {
        return Err(format!("没有从雨课堂返回里找到课程，Cookie 可能缺少登录态：{}", response_message(&v, &text)));
    }
    if course_id.trim().is_empty() {
        return Ok(json!({
            "ok": true, "platform": "yuketang", "platformName": "雨课堂",
            "stage": "courses", "courses": acc.courses, "items": [], "draft": Value::Null,
            "message": format!("已读取 {} 门课程，选择一门课程继续读取作业目录", acc.courses.len()),
            "warnings": []
        }));
    }
    let selected = acc.courses.iter().find(|c| c.get("id").and_then(|x| x.as_str()) == Some(course_id.trim()));
    let course_name = selected.and_then(|c| c.get("name")).and_then(|x| x.as_str()).unwrap_or("雨课堂课程").to_string();
    let mut sku_id = selected.and_then(|c| c.get("skuId")).and_then(|x| x.as_str()).map(|s| s.to_string()).unwrap_or_default();
    let mut warnings: Vec<String> = Vec::new();
    // 班级信息里通常带 sku_id
    if let Ok((st, _, t)) = http.get(&format!("{}/v2/api/web/classrooms/{}?role=5", http.base, course_id.trim())).await {
        if (200..300).contains(&st) {
            if let Some(v) = parse_json_text(&t) {
                if sku_id.is_empty() {
                    let mut ids = Vec::new();
                    collect_ids_for_keys(&v, &["sku_id", "skuId"], &mut ids, 0);
                    sku_id = ids.first().cloned().unwrap_or_default();
                }
            }
        }
    }
    if sku_id.is_empty() {
        let mut ids = Vec::new();
        for c in &acc.courses {
            if c.get("id").and_then(|x| x.as_str()) == Some(course_id.trim()) {
                if let Some(s) = c.get("skuId").and_then(|x| x.as_str()) { if !s.is_empty() { ids.push(s.to_string()); } }
            }
        }
        sku_id = ids.first().cloned().unwrap_or_default();
    }
    if sku_id.is_empty() {
        return Ok(json!({
            "ok": true, "platform": "yuketang", "platformName": "雨课堂",
            "stage": "items", "courses": acc.courses, "items": [], "draft": Value::Null,
            "message": "已选中课程，但没有拿到 sku_id，暂时无法读取待办作业。请进入课程后复制作业页面链接，用链接抓取题目。",
            "warnings": []
        }));
    }
    let todo_url = format!("{}/c27/online_courseware/course/classroom/{}/{}/todo_list/?client_type=h5&classroom_id={}", http.base, course_id.trim(), sku_id, course_id.trim());
    let (st, _, t) = http.get(&todo_url).await?;
    if !(200..300).contains(&st) {
        return Err(format!("雨课堂作业目录返回 HTTP {st}"));
    }
    let Some(tv) = parse_json_text(&t) else {
        return Err("雨课堂作业目录返回了非 JSON 内容，接口结构可能已更新。可直接粘贴作业页面链接抓取题目。".into());
    };
    let mut items: Vec<Value> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    collect_remote_items(&tv, &mut items, &mut seen, 0);
    let mut questions: Vec<Value> = Vec::new();
    let mut first_deadline = String::new();
    let mut tried = 0;
    for item in items.iter().take(3) {
        let Some(card_id) = item.get("id").and_then(|x| x.as_str()) else { continue; };
        tried += 1;
        if first_deadline.is_empty() {
            if let Some(d) = item.get("deadline").and_then(|x| x.as_str()) { first_deadline = d.to_string(); }
        }
        let detail_url = format!("{}/v/cards/learning_cards_detail/{}", http.base, card_id);
        if let Ok((s, _, dtext)) = http.get(&detail_url).await {
            if (200..300).contains(&s) {
                if let Some(dv) = parse_json_text(&dtext) {
                    // 详情里可能有标题、截止时间
                    if let Some(obj) = dv.pointer("/data") {
                        let dl = get_str(obj, &["deadline", "deadlineStr", "end_time", "endTime"]);
                        if first_deadline.is_empty() { first_deadline = dl; }
                    }
                }
            }
        }
        let info_url = format!("{}/v/cards/cards_info/{}/", http.base, card_id);
        if let Ok((s, _, itext)) = http.get(&info_url).await {
            if (200..300).contains(&s) {
                if let Some(iv) = parse_json_text(&itext) {
                    let mut qs = questions_from_json(&iv);
                    if qs.is_empty() {
                        let mut pids = Vec::new();
                        collect_ids_for_keys(&iv, &["problem_id", "problemId", "ProblemID", "problem_id_str"], &mut pids, 0);
                        for pid in pids.into_iter().take(12) {
                            let purl = format!("{}/v/cards/problem_detail/{}/", http.base, pid);
                            if let Ok((ps, _, pt)) = http.get(&purl).await {
                                if (200..300).contains(&ps) {
                                    if let Some(pv) = parse_json_text(&pt) {
                                        qs.extend(questions_from_json(&pv));
                                    }
                                }
                            }
                        }
                    }
                    questions.extend(qs);
                }
            }
        }
    }
    let mut seen_q: HashSet<String> = HashSet::new();
    questions.retain(|q| {
        let k = q.get("stem").and_then(|x| x.as_str()).unwrap_or("").trim().to_lowercase();
        !k.is_empty() && seen_q.insert(k)
    });
    if questions.is_empty() {
        warnings.push(format!("已读取 {} 个作业目录项（尝试解析 {} 项），但题面接口没有返回可识别题目。", items.len(), tried));
        return Ok(json!({
            "ok": true, "platform": "yuketang", "platformName": "雨课堂",
            "stage": "items", "courses": acc.courses, "items": items, "draft": Value::Null,
            "message": "已读取作业目录；可点“打开原页”复制题面后用“粘贴文本”，或粘贴作业页链接再抓取。",
            "warnings": warnings
        }));
    }
    let title = format!("{course_name} · 雨课堂作业");
    let draft = draft_from_questions(&title, &course_name, "yuketang", &format!("雨课堂·{course_name}"), "online", &first_deadline, questions, warnings.clone());
    Ok(json!({
        "ok": true, "platform": "yuketang", "platformName": "雨课堂",
        "stage": "draft", "courses": acc.courses, "items": items, "draft": draft,
        "message": "已从雨课堂读取作业题目，请核对后导入",
        "warnings": warnings
    }))
}

async fn fetch_chaoxing(http: &Http, course_ref: &str) -> Result<Value, String> {
    let (status, _, text) = http.get("https://mooc1-api.chaoxing.com/mycourse/backclazzdata?view=json&rss=1").await?;
    if !(200..300).contains(&status) {
        return Err(format!("学习通课程列表返回 HTTP {status}，Cookie 可能已失效"));
    }
    let Some(v) = parse_json_text(&text) else {
        return Err("学习通返回的不是 JSON（Cookie 可能无效或被重定向到登录页）。".into());
    };
    let mut acc = CourseAcc::default();
    collect_chaoxing_courses(&v, &mut acc);
    if acc.courses.is_empty() {
        return Err(format!("没有从学习通返回里找到课程，Cookie 可能缺少登录态：{}", response_message(&v, &text)));
    }
    if course_ref.trim().is_empty() {
        return Ok(json!({
            "ok": true, "platform": "chaoxing", "platformName": "学习通",
            "stage": "courses", "courses": acc.courses, "items": [], "draft": Value::Null,
            "message": format!("已读取 {} 门课程，选择一门课程继续读取作业目录", acc.courses.len()),
            "warnings": []
        }));
    }
    let parts: Vec<&str> = course_ref.trim().split('|').collect();
    if parts.len() < 2 {
        return Err("学习通课程参数缺少班级信息，请重新读取课程列表后选择".into());
    }
    let (course_id, class_id) = (parts[0], parts[1]);
    let cpi = parts.get(2).copied().unwrap_or("");
    let course_name = acc.courses.iter()
        .find(|c| c.get("id").and_then(|x| x.as_str()) == Some(course_ref.trim()))
        .and_then(|c| c.get("name")).and_then(|x| x.as_str()).unwrap_or("学习通课程").to_string();
    let middle = format!("https://mooc1.chaoxing.com/visit/stucoursemiddle?courseid={course_id}&clazzid={class_id}&cpi={cpi}&ismooc2=1&v=2");
    let (st, _, html) = http.get(&middle).await?;
    if !(200..300).contains(&st) {
        return Err(format!("学习通课程中间页返回 HTTP {st}"));
    }
    let work_enc = html_input_value(&html, "workEnc");
    let enc = html_input_value(&html, "enc");
    let openc = html_input_value(&html, "openc");
    let mut warnings: Vec<String> = Vec::new();
    if work_enc.is_empty() && enc.is_empty() {
        return Ok(json!({
            "ok": true, "platform": "chaoxing", "platformName": "学习通",
            "stage": "items", "courses": acc.courses, "items": [], "draft": Value::Null,
            "message": "课程页没有返回作业令牌（可能该课程没有作业，或页面需要动态加载）。请粘贴作业页面链接抓取。",
            "warnings": []
        }));
    }
    let ts = chrono::Utc::now().timestamp_millis();
    let list_url = format!("https://mooc1.chaoxing.com/mooc2/work/list?courseId={course_id}&classId={class_id}&cpi={cpi}&ut=s&openc={openc}&enc={work_enc}&t={ts}&stuenc={enc}&isdisplaytable=1");
    let (st, _, list_html) = http.get(&list_url).await?;
    let mut items: Vec<Value> = Vec::new();
    if (200..300).contains(&st) {
        if let Ok(re) = Regex::new(r#"(?is)<a[^>]+href\s*=\s*["']([^"']*(?:work/view|workId|mooc2/work)[^"']*)["'][^>]*>(.*?)</a>"#) {
            let mut seen: HashSet<String> = HashSet::new();
            for c in re.captures_iter(&list_html) {
                let href = c.get(1).map(|m| m.as_str()).unwrap_or("").replace("&amp;", "&");
                let title = html_to_text(c.get(2).map(|m| m.as_str()).unwrap_or("")).trim().chars().take(100).collect::<String>();
                let url = if href.starts_with("http") { href.clone() } else { format!("https://mooc1.chaoxing.com{}", if href.starts_with('/') { "" } else { "/" }) + href.trim_start_matches('/') };
                if title.is_empty() && !href.contains("work") { continue; }
                if seen.insert(url.clone()) {
                    items.push(json!({"id": url, "title": if title.is_empty() { "学习通作业".to_string() } else { title }, "deadline": "", "url": url}));
                }
                if items.len() >= 60 { break; }
            }
        }
    } else {
        warnings.push(format!("作业列表返回 HTTP {st}"));
    }
    if items.is_empty() { warnings.push("已读取课程页，但作业列表为空或结构已变化".to_string()); }
    Ok(json!({
        "ok": true, "platform": "chaoxing", "platformName": "学习通",
        "stage": "items", "courses": acc.courses, "items": items, "draft": Value::Null,
        "message": if items.is_empty() { "没有读取到作业目录，可直接粘贴作业页面链接抓取".to_string() } else { format!("已读取 {} 个作业目录项；点击“打开原页”查看，或粘贴作业链接抓取题面", items.len()) },
        "warnings": warnings
    }))
}

pub async fn fetch_online(platform: &str, cookie: &str, url: &str, course_id: &str, host: &str) -> Result<Value, String> {
    let p = platform.trim();
    if p == "coursegrading" {
        return Err("CourseGrading 是学校内网的 C 语言程序设计学习系统，暂不支持直接接入。请改用本地文件或粘贴文本导入。".into());
    }
    if !matches!(p, "yuketang" | "chaoxing" | "unipus" | "zhihuishu") {
        return Err("未知的在线学习平台".into());
    }
    if cookie.len() > 12000 {
        return Err("Cookie 过长，请只粘贴 Cookie 请求头的值".into());
    }
    let http = Http::new(p, cookie, host)?;
    if !url.trim().is_empty() {
        let (final_url, body) = fetch_url(&http, p, url, host).await?;
        let title_guess = html_title(&body);
        let title_hint = if title_guess.is_empty() { format!("{} · 在线作业", crate::assign_parse::platform_name(p)) } else { title_guess };
        let mut draft = parse_remote_body(body.as_bytes(), p, &final_url, &title_hint)?;
        let qcount = draft.get("questions").and_then(|x| x.as_array()).map(|a| a.len()).unwrap_or(0);
        let mut warnings: Vec<String> = draft.get("warnings").and_then(|x| x.as_array())
            .map(|a| a.iter().filter_map(|v| v.as_str().map(|s| s.to_string())).collect())
            .unwrap_or_default();
        if qcount == 0 {
            let plain = html_to_text(&body);
            if plain.contains("扫码登录") || plain.contains("请登录") || plain.contains("账号登录") || final_url.contains("passport") {
                warnings.push("页面看起来是登录页，Cookie 可能已过期或缺少登录态。".into());
            } else {
                warnings.push("页面可能需要 JavaScript 动态加载，静态抓取没有拿到题面。可在浏览器打开作业后全选复制，用“粘贴文本”导入。".into());
            }
        }
        if let Some(obj) = draft.as_object_mut() {
            obj.insert("warnings".into(), json!(warnings));
        }
        let stage = if qcount > 0 { "draft" } else { "empty" };
        return Ok(json!({
            "ok": true, "platform": p, "platformName": crate::assign_parse::platform_name(p),
            "stage": stage, "courses": [], "items": [], "draft": draft,
            "message": if qcount > 0 { format!("已从页面识别 {} 道题，请核对后导入", qcount) } else { "已读取页面，但没有识别到题目".to_string() },
            "warnings": warnings
        }));
    }
    match p {
        "yuketang" => fetch_yuketang(&http, course_id).await,
        "chaoxing" => fetch_chaoxing(&http, course_id).await,
        "unipus" => Ok(json!({
            "ok": true, "platform": "unipus", "platformName": "U校园",
            "stage": "empty", "courses": [], "items": [], "draft": Value::Null,
            "message": "U校园请粘贴作业页面链接或使用页面快照导入：接口需要动态签名，暂不模拟账号登录。",
            "warnings": ["未填写页面链接。点击下方“粘贴文本”也可直接导入复制的题面。"]
        })),
        "zhihuishu" => Ok(json!({
            "ok": true, "platform": "zhihuishu", "platformName": "知到",
            "stage": "empty", "courses": [], "items": [], "draft": Value::Null,
            "message": "知到请粘贴作业页面链接或使用页面快照导入：不同学校的章节测验接口不同，暂不模拟账号登录。",
            "warnings": ["未填写页面链接。点击下方“粘贴文本”也可直接导入复制的题面。"]
        })),
        _ => Err("未知的在线学习平台".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_allowlist_blocks_other_domains() {
        assert!(host_allowed("yuketang", "www.yuketang.cn"));
        assert!(host_allowed("yuketang", "gxnu.yuketang.cn"));
        assert!(!host_allowed("yuketang", "evil.com"));
        assert!(!host_allowed("yuketang", "yuketang.cn.evil.com"));
        assert!(host_allowed("chaoxing", "mooc1.chaoxing.com"));
        assert!(host_allowed("unipus", "ucontent.unipus.cn"));
        assert!(host_allowed("zhihuishu", "hike.zhihuishu.com"));
        assert!(!host_allowed("coursegrading", "10.0.0.1"));
    }

    #[test]
    fn normalizes_hosts_and_rejects_coursegrading() {
        assert_eq!(normalize_host("yuketang", "").unwrap(), "www.yuketang.cn");
        assert_eq!(normalize_host("yuketang", "https://gxnu.yuketang.cn/web").unwrap(), "gxnu.yuketang.cn");
        assert!(normalize_host("yuketang", "evil.com").is_err());
        assert!(normalize_host("coursegrading", "").is_err());
    }

    #[test]
    fn extracts_yuketang_courses_flexibly() {
        let v = json!({"code": 0, "data": {"course_arr": [
            {"classroom_id": 123, "course_name": "高等数学", "course_id": 9},
            {"classroomId": "456", "name": "大学英语"}
        ]}});
        let mut acc = CourseAcc::default();
        collect_yuketang_courses(&v, &mut acc, 0);
        assert_eq!(acc.courses.len(), 2);
        assert_eq!(acc.courses[0]["id"], "123");
        assert_eq!(acc.courses[1]["name"], "大学英语");
    }

    #[test]
    fn extracts_chaoxing_courses_and_items() {
        let v = json!({"channelList": [
            {"content": {"id": 555, "courseid": 777, "cpi": "abc", "name": "C语言", "course": {"data": [{"id": 777, "title": "程序设计基础"}]}}}
        ]});
        let mut acc = CourseAcc::default();
        collect_chaoxing_courses(&v, &mut acc);
        assert_eq!(acc.courses.len(), 1);
        assert_eq!(acc.courses[0]["id"], "777|555|abc");
        assert_eq!(acc.courses[0]["name"], "程序设计基础");

        let todo = json!({"data": {"todo_list": [
            {"card_id": 88, "title": "第一章作业", "type": 7, "deadline": "2026-12-31"},
            {"type": 7, "leaf_id": 99, "cardTitle": "第二章作业"}
        ]}});
        let mut items = Vec::new();
        let mut seen = HashSet::new();
        collect_remote_items(&todo, &mut items, &mut seen, 0);
        assert_eq!(items.len(), 2, "{items:?}");
        assert_eq!(items[0]["title"], "第一章作业");
    }

    #[test]
    fn parses_chaoxing_hidden_input_tokens() {
        let html = r#"<input type="hidden" value="wen234" id="workEnc"><input id='openc' value='op1'><input value="e9" id="enc">"#;
        assert_eq!(html_input_value(html, "workEnc"), "wen234");
        assert_eq!(html_input_value(html, "openc"), "op1");
        assert_eq!(html_input_value(html, "enc"), "e9");
        assert_eq!(html_input_value(html, "missing"), "");
    }

    #[test]
    fn platform_registry_has_five_entries() {
        let p = platforms();
        assert_eq!(p.as_array().unwrap().len(), 5);
        assert_eq!(p[4]["id"], "coursegrading");
        assert_eq!(p[4]["status"], "unsupported");
    }
}
