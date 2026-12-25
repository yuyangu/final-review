//! 作业题目解析：本地文档（docx / pdf / md / txt / html / json / har）与在线页面正文。
//! 解析保持“宽松提取、保留原文”的原则：识别题型、题干、选项、答案与解析，
//! 识别不了的内容原样留在题干里，导入前由用户预览确认。

use flate2::read::ZlibDecoder;
use quick_xml::events::Event;
use quick_xml::Reader;
use regex::Regex;
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};
use std::io::{Cursor, Read};
use std::path::Path;

const MAX_FILE_BYTES: usize = 32 * 1024 * 1024;

pub fn platform_name(id: &str) -> &'static str {
    match id {
        "yuketang" => "雨课堂",
        "chaoxing" => "学习通",
        "unipus" => "U校园",
        "zhihuishu" => "知到",
        "coursegrading" => "CourseGrading",
        "local" => "本地文件",
        "text" => "粘贴文本",
        "online" => "在线抓取",
        _ => "其他来源",
    }
}

fn guess_course(text: &str) -> String {
    let t = text.to_lowercase();
    let pairs: &[(&[&str], &str)] = &[
        (&["c语言", "程序设计基础", "程序设计c", "c program"], "程序设计基础(C)"),
        (&["高等数学", "高数", "微积分"], "高等数学"),
        (&["新视野", "大学英语", "英语"], "大学英语"),
        (&["数字电路", "数字逻辑"], "数字电路"),
        (&["软件工程"], "软件工程"),
    ];
    for (keys, name) in pairs {
        if keys.iter().any(|k| t.contains(k)) {
            return (*name).to_string();
        }
    }
    String::new()
}

fn detect_due_date(text: &str) -> String {
    let patterns = [
        r"(?:截止|截至)(?:时间|日期)?\s*[:：]?\s*(\d{4}[-/年.]\d{1,2}[-/月.]\d{1,2}日?(?:\s+\d{1,2}:\d{2}(?::\d{2})?)?)",
        r"作业时间[^\n~～]*[~～]\s*(\d{4}[-/年.]\d{1,2}[-/月.]\d{1,2}日?(?:\s+\d{1,2}:\d{2}(?::\d{2})?)?)",
    ];
    for p in patterns {
        if let Ok(re) = Regex::new(p) {
            if let Some(c) = re.captures(text) {
                let raw = c.get(1).map(|m| m.as_str()).unwrap_or("").replace('年', "-").replace('月', "-").replace('日', " ");
                return raw.split_whitespace().collect::<Vec<_>>().join(" ");
            }
        }
    }
    String::new()
}

fn is_generic_heading(line: &str) -> bool {
    let s = line.trim().trim_matches(|c: char| c == '：' || c == ':' || c == '#' || c == '*').trim();
    if s.is_empty() || s.len() > 60 {
        return true;
    }
    if s.starts_with("目录") || s.starts_with("使用说明") || s.starts_with("注意事项") || s.starts_with("说明") {
        return true;
    }
    if section_type_of(s).is_some() {
        return true;
    }
    let lower = s.to_lowercase();
    ["题目与选项", "听力原文", "全文翻译", "问题描述", "输入形式", "输出形式", "样例", "解析", "答案", "作答", "score", "question"]
        .iter()
        .any(|w| lower.starts_with(w))
}

fn detect_title(lines: &[String], fallback: &str) -> String {
    for l in lines.iter().take(80) {
        let s = clean_line(l);
        if s.is_empty() || s.len() < 2 || s.chars().count() > 64 {
            continue;
        }
        if is_generic_heading(&s) || question_start_info(&s).is_some() {
            continue;
        }
        if s.starts_with("Part ") || s.starts_with("Unit ") || s.starts_with("第") && s.contains("章") && s.len() < 8 {
            continue;
        }
        // 题干式长句不作为标题
        if s.ends_with('？') || s.ends_with('?') || s.ends_with('。') || s.ends_with('．') || s.ends_with('.') {
            continue;
        }
        let truncated: String = s.chars().take(64).collect();
        return truncated;
    }
    let stem = Path::new(fallback).file_stem().and_then(|x| x.to_str()).unwrap_or(fallback);
    if stem.trim().is_empty() { "未命名作业".to_string() } else { stem.trim().chars().take(64).collect() }
}

fn clean_line(line: &str) -> String {
    let mut s = line.trim().to_string();
    if let Some(r) = s.strip_prefix('>') {
        s = r.trim_start().to_string();
    }
    while s.starts_with('#') {
        s = s.trim_start_matches('#').trim_start().to_string();
    }
    if let Ok(re) = Regex::new(r"^\*\*(\d{1,3})\s*[.．、]\s*\*\*\s*") {
        s = re.replace(&s, "$1. ").to_string();
    }
    if s.starts_with("**") {
        s = s.trim_start_matches('*').trim_start().to_string();
        if s.ends_with("**") {
            s = s.trim_end_matches('*').trim_end().to_string();
        }
    }
    s
}

fn section_type_of(line: &str) -> Option<&'static str> {
    let mut s = clean_line(line);
    if s.is_empty() || s.chars().count() > 60 {
        return None;
    }
    // 去掉“一、”“（一）”“1.”等编号前缀
    if let Ok(re) = Regex::new(r"^(?:第?[一二三四五六七八九十百\d]+\s*[章节部分]?\s*[、.．:：)）]?\s*|[（(][一二三四五六七八九十\d]+[)）]\s*)+") {
        s = re.replace(&s, "").to_string();
    }
    let s = s.trim();
    let table: &[(&str, &str)] = &[
        ("多项选择", "choice"), ("多选题", "choice"), ("单选题", "choice"), ("单项选择题", "choice"),
        ("选择题", "choice"), ("判断题", "tf"), ("填空题", "blank"), ("简答题", "short"),
        ("解答题", "short"), ("计算题", "short"), ("证明题", "short"), ("编程题", "short"),
        ("程序设计题", "short"), ("名词解释", "short"), ("论述题", "short"), ("案例分析", "short"),
        ("综合题", "short"), ("应用题", "short"), ("编程", "short"),
    ];
    for (k, v) in table {
        if s.starts_with(k) {
            let rest = &s[k.len()..];
            let rest = rest.trim().trim_matches(|c: char| "（()）题数：: ".contains(c) || c.is_ascii_digit() || c.is_whitespace());
            if rest.is_empty() || s.len() <= k.len() + 16 {
                return Some(v);
            }
        }
    }
    None
}

fn type_from_word(word: &str) -> Option<&'static str> {
    let w = word.trim();
    if w.is_empty() { return None; }
    if w.contains("判断") || w.eq_ignore_ascii_case("tf") || w.eq_ignore_ascii_case("judge") { return Some("tf"); }
    if w.contains("填空") || w.eq_ignore_ascii_case("fill") || w.eq_ignore_ascii_case("blank") { return Some("blank"); }
    if w.contains("选择") || w.contains("单选") || w.contains("多选") || w.eq_ignore_ascii_case("choice") || w.eq_ignore_ascii_case("single") || w.eq_ignore_ascii_case("multi") || w.eq_ignore_ascii_case("multiple") {
        return Some("choice");
    }
    if w.contains("简答") || w.contains("解答") || w.contains("计算") || w.contains("证明") || w.contains("编程") || w.contains("程序") || w.contains("名词") || w.contains("论述") || w.contains("综合") || w.contains("应用") || w.contains("分析") || w.eq_ignore_ascii_case("short") || w.eq_ignore_ascii_case("essay") {
        return Some("short");
    }
    None
}

/// 识别题号行：返回 (题号, 首行剩余文本, 显式题型)。
fn question_start_info(line: &str) -> Option<(u32, String, Option<&'static str>)> {
    let s = clean_line(line);
    if s.is_empty() { return None; }
    if let Ok(re) = Regex::new(r"^第\s*(\d{1,3})\s*题\s*(?:[·.．:：、\-—]+\s*)?(.*)$") {
        if let Some(c) = re.captures(&s) {
            let n: u32 = c.get(1)?.as_str().parse().ok()?;
            let rest = c.get(2).map(|m| m.as_str()).unwrap_or("").trim().to_string();
            let explicit = type_from_word(rest.trim_matches(|ch: char| "【】[]（）()·.．:：、-— ".contains(ch)));
            return Some((n, rest, explicit));
        }
    }
    for pat in [r"^(\d{1,3})\s*[.．、]\s*(.+)$", r"^[（(]\s*(\d{1,3})\s*[)）]\s*(.+)$"] {
        if let Ok(re) = Regex::new(pat) {
            if let Some(c) = re.captures(&s) {
                let n: u32 = c.get(1)?.as_str().parse().ok()?;
                if n == 0 || n > 300 { return None; }
                let rest = c.get(2).map(|m| m.as_str()).unwrap_or("").trim().to_string();
                if rest.is_empty() { return None; }
                return Some((n, rest, None));
            }
        }
    }
    None
}

#[derive(Default)]
struct RawQuestion {
    number: u32,
    section_type: Option<&'static str>,
    explicit_type: Option<&'static str>,
    lines: Vec<String>,
}

fn normalize_text(input: &str) -> String {
    input
        .replace("\r\n", "\n")
        .replace('\r', "\n")
        .replace('\u{3000}', " ")
        .replace('\u{00a0}', " ")
        .replace('\u{200b}', "")
        .replace('\u{feff}', "")
}

fn strip_inline_answer_markers(text: &str) -> (String, Vec<String>) {
    let mut answers: Vec<String> = Vec::new();
    let mut out = text.to_string();
    // 【正确答案：C】 / 【答案：...】 / 【 正确答案: C】
    if let Ok(re) = Regex::new(r"【\s*(?:正确|标准|参考)?\s*答案\s*[:：]\s*([^】]+)】") {
        for c in re.captures_iter(&out) {
            if let Some(m) = c.get(1) {
                let v = m.as_str().trim().to_string();
                if !v.is_empty() && !answers.iter().any(|x| x == &v) { answers.push(v); }
            }
        }
        out = re.replace_all(&out, "").to_string();
    }
    // 【答案】C. xxx（方括号后同行）
    if let Ok(re) = Regex::new(r"【\s*(?:正确|标准|参考)?\s*答案\s*】\s*([^\n]*)") {
        for c in re.captures_iter(&out) {
            if let Some(m) = c.get(1) {
                let v = m.as_str().trim().to_string();
                if !v.is_empty() && !answers.iter().any(|x| x == &v) { answers.push(v); }
            }
        }
        out = re.replace_all(&out, "").to_string();
    }
    // 遗留的【答案】
    if let Ok(re) = Regex::new(r"【\s*(?:正确|标准|参考)?\s*答案\s*】") {
        out = re.replace_all(&out, "").to_string();
    }
    // 〔B〕【正确答案：B】里的作答标记
    if let Ok(re) = Regex::new(r"〔[^〕]{1,24}〕\s*(?=【\s*(?:正确|标准)?\s*答案)") {
        out = re.replace_all(&out, "").to_string();
    }
    // （正确答案：C）这种圆括号内答案
    if let Ok(re) = Regex::new(r"[（(]\s*(?:正确|标准|参考)?\s*答案\s*[:：]\s*([^）)]+)[）)]") {
        for c in re.captures_iter(&out) {
            if let Some(m) = c.get(1) {
                let v = m.as_str().trim().to_string();
                if !v.is_empty() && !answers.iter().any(|x| x == &v) { answers.push(v); }
            }
        }
        out = re.replace_all(&out, "").to_string();
    }
    (out, answers)
}

fn strip_inline_type_marker(stem: &str) -> (String, Option<&'static str>) {
    if let Ok(re) = Regex::new(r"^\s*[【\[（(]\s*(单选题|单项选择题|多选题|多项选择题|选择题|判断题|填空题|简答题|解答题|计算题|证明题|编程题|程序设计题|名词解释|论述题|综合题|应用题)\s*[】\]）)]\s*") {
        if let Some(c) = re.captures(stem) {
            let word = c.get(1).map(|m| m.as_str()).unwrap_or("");
            let rest = stem[c.get(0).map(|m| m.end()).unwrap_or(0)..].trim_start().to_string();
            return (rest, type_from_word(word));
        }
    }
    (stem.to_string(), None)
}

fn split_options(text: &str) -> (String, Vec<String>) {
    // 找 A 选项：前面是行首、空白或常见结束标点
    let re_a = Regex::new(r"(?m)(?:^|[\s。；;】）)!！?？:：])\s*A\s*[.．、]").unwrap();
    let Some(m_a) = re_a.find(text) else {
        return (text.trim().to_string(), Vec::new());
    };
    let a_marker_start = text[m_a.start()..m_a.end()].find('A').map(|i| m_a.start() + i).unwrap_or(m_a.start());
    let marker_a_end = re_a.find(&text[m_a.start()..]).map(|m| m_a.start() + m.end()).unwrap_or(m_a.end());
    let stem = text[..a_marker_start].trim().to_string();
    if stem.is_empty() { return (text.trim().to_string(), Vec::new()); }
    let mut positions: Vec<(usize, usize, char)> = vec![(a_marker_start, marker_a_end, 'A')];
    let mut cursor = marker_a_end;
    for ch in ['B', 'C', 'D', 'E', 'F', 'G', 'H'] {
        let re_next = Regex::new(&format!(r"{}\s*[.．、]", ch)).unwrap();
        let Some(m) = re_next.find(&text[cursor..]) else { break; };
        let start = cursor + m.start();
        let end = cursor + m.end();
        // 选项之间距离过大时不认为还有后续选项
        if start - cursor > 4000 { break; }
        positions.push((start, end, ch));
        cursor = end;
    }
    if positions.len() < 2 { return (text.trim().to_string(), Vec::new()); }
    let mut opts: Vec<String> = Vec::new();
    for i in 0..positions.len() {
        let start = positions[i].1;
        let end = if i + 1 < positions.len() { positions[i + 1].0 } else { text.len() };
        let mut opt = text[start..end].trim().to_string();
        opt = opt.trim_end_matches(|c: char| c == '。' || c == '；' || c == ';').trim().to_string();
        // 选项末尾若残留答案标记后的句号，不处理正文中的句号
        opt = opt.replace(['\n', '\r'], " ");
        let opt = Regex::new(r"\s{2,}").unwrap().replace_all(&opt, " ").trim().to_string();
        if opt.is_empty() { return (text.trim().to_string(), Vec::new()); }
        opts.push(opt);
    }
    (stem, opts)
}

fn normalize_tf(s: &str) -> Option<bool> {
    let t = s.trim().trim_matches(|c: char| "【】[]（）() .。:：".contains(c)).to_lowercase();
    if t.is_empty() { return None; }
    if ["对", "正确", "√", "✓", "true", "t", "是", "yes", "y", "1", "a"].iter().any(|x| t == *x) { return Some(true); }
    if ["错", "错误", "×", "✗", "x", "false", "f", "否", "no", "n", "0", "b"].iter().any(|x| t == *x) { return Some(false); }
    if t.starts_with('对') || t.starts_with("正确") || t.starts_with("√") { return Some(true); }
    if t.starts_with('错') || t.starts_with("错误") || t.starts_with('×') { return Some(false); }
    None
}

fn parse_choice_answer(ans_text: &str, opt_count: usize) -> Option<usize> {
    let t = ans_text.trim();
    if t.is_empty() { return None; }
    if let Ok(re) = Regex::new(r"(?i)(?:^|[\s:：【（(])([A-H])(?:[.．、:：\s）)]|$)") {
        if let Some(c) = re.captures(t) {
            let idx = (c.get(1)?.as_str().to_uppercase().chars().next()? as u8).checked_sub(b'A')? as usize;
            if idx < opt_count { return Some(idx); }
        }
    }
    let cleaned = t.trim_matches(|c: char| "【】[]（）() .。:：".contains(c));
    if cleaned.len() == 1 {
        let b = cleaned.to_uppercase().as_bytes()[0];
        if (b'A'..=b'H').contains(&b) {
            let idx = (b - b'A') as usize;
            if idx < opt_count { return Some(idx); }
        }
    }
    if let Ok(n) = t.parse::<usize>() {
        if n < opt_count { return Some(n); }
    }
    None
}

fn parse_block(lines: &[String], section_type: Option<&'static str>, explicit_type: Option<&'static str>) -> Option<Value> {
    let raw = lines.join("\n");
    if raw.trim().is_empty() { return None; }
    let (body_no_answers, mut answers) = strip_inline_answer_markers(&raw);
    let clean_lines: Vec<String> = body_no_answers.lines().map(|l| l.trim_end().to_string()).collect();

    let mut stem_lines: Vec<String> = Vec::new();
    let mut ans_lines: Vec<String> = Vec::new();
    let mut exp_lines: Vec<String> = Vec::new();
    #[derive(PartialEq)]
    enum Mode { Stem, Answer, Exp }
    let mut mode = Mode::Stem;
    let mut code_like = false;

    let re_score = Regex::new(r"^\s*得分\s*[:：]").unwrap();
    let re_plain_ans = Regex::new(r"^\s*(?:标准答案|参考答案|正确答案|答案解析?)\s*[:：]?\s*(.*)$").unwrap();
    let re_plain_exp = Regex::new(r"^\s*(?:【\s*(?:解析|详解|分析)\s*】|(?:解析|详解|分析|讲解)\s*[:：])\s*(.*)$").unwrap();
    let re_skip = Regex::new(r"^\s*(?:作答原图|我的作答|参考答案及评分标准)\s*[:：]?\s*$").unwrap();
    let re_my_answer = Regex::new(r"^\s*(?:我的答案|考生答案|作答|我的选择)\s*[:：]").unwrap();
    let re_inline_answer = Regex::new(r"(?i)(?:正确答案|参考答案|标准答案|correct\s*answer|answer)\s*[:：]\s*([A-Ha-h]|正确|错误|对|错|√|×|true|false|[^\n，。；]{1,24})").unwrap();
    let re_en_answer = Regex::new(r"(?i)^\s*(?:answer|correct\s*answer)\s*[:：]\s*(.*)$").unwrap();

    for line in &clean_lines {
        let t = line.trim();
        if t.is_empty() {
            match mode {
                Mode::Stem => if !stem_lines.last().map(|x: &String| x.is_empty()).unwrap_or(true) { stem_lines.push(String::new()); },
                Mode::Answer => if !ans_lines.last().map(|x: &String| x.is_empty()).unwrap_or(true) { ans_lines.push(String::new()); },
                Mode::Exp => if !exp_lines.last().map(|x: &String| x.is_empty()).unwrap_or(true) { exp_lines.push(String::new()); },
            }
            continue;
        }
        if re_score.is_match(t) { continue; }
        if re_skip.is_match(t) { continue; }
        if re_my_answer.is_match(t) {
            if let Some(c) = re_inline_answer.captures(t) {
                let v = c.get(1).map(|m| m.as_str().trim().to_string()).unwrap_or_default();
                if !v.is_empty() && !answers.iter().any(|a| a == &v) { answers.push(v); }
            }
            continue;
        }
        if let Some(c) = re_en_answer.captures(t) {
            let v = c.get(1).map(|m| m.as_str().trim().to_string()).unwrap_or_default();
            if !v.is_empty() { mode = Mode::Answer; ans_lines.push(v); }
            continue;
        }
        if let Some(rest) = t.strip_prefix("我的作答（转写）：").or_else(|| t.strip_prefix("我的作答(转写)：")) {
            let _ = rest;
            continue;
        }
        if let Some(rest) = t.strip_prefix("题目：").or_else(|| t.strip_prefix("题目:")) {
            mode = Mode::Stem;
            stem_lines.push(rest.trim().to_string());
            continue;
        }
        if let Some(c) = re_plain_exp.captures(t) {
            mode = Mode::Exp;
            let rest = c.get(1).map(|m| m.as_str()).unwrap_or("").trim();
            if !rest.is_empty() { exp_lines.push(rest.to_string()); }
            continue;
        }
        if let Some(c) = re_plain_ans.captures(t) {
            let key = c.get(0).map(|m| m.as_str()).unwrap_or("");
            if key.contains("解析") {
                mode = Mode::Exp;
                let rest = c.get(1).map(|m| m.as_str()).unwrap_or("").trim();
                if !rest.is_empty() { exp_lines.push(rest.to_string()); }
            } else {
                mode = Mode::Answer;
                let rest = c.get(1).map(|m| m.as_str()).unwrap_or("").trim();
                if !rest.is_empty() {
                    if key.contains("标准答案") || key.contains("参考答案") || key.contains("正确答案") {
                        if !answers.iter().any(|a| a == rest) { answers.push(rest.to_string()); }
                    } else if ans_lines.is_empty() {
                        ans_lines.push(rest.to_string());
                    }
                }
            }
            continue;
        }
        if t.starts_with("参考代码") || t.starts_with("参考程序") || t == "参考答案" || t == "答案" {
            mode = Mode::Answer;
            code_like = true;
            continue;
        }
        if t.starts_with("【问题描述】") || t.starts_with("【输入形式】") || t.starts_with("【输出形式】") ||
            t.starts_with("【样例输入】") || t.starts_with("【样例输出】") || t.starts_with("【样例说明】") ||
            t.starts_with("【评分标准】") || t.starts_with("【数据范围】") || t.starts_with("【提示】") {
            if mode != Mode::Stem { mode = Mode::Stem; }
            stem_lines.push(t.to_string());
            continue;
        }
        match mode {
            Mode::Stem => stem_lines.push(line.trim().to_string()),
            Mode::Answer => ans_lines.push(line.trim_end().to_string()),
            Mode::Exp => exp_lines.push(line.trim_end().to_string()),
        }
    }

    let mut stem_text = collapse_blank_lines(&stem_lines.join("\n"));
    let mut ans_text = if !answers.is_empty() { answers.join("；") } else { collapse_blank_lines(&ans_lines.join("\n")) };
    let exp_text = collapse_blank_lines(&exp_lines.join("\n"));

    // 行内题型标记：【单选题】...
    let (mut stem_clean, inline_type) = strip_inline_type_marker(&stem_text);
    stem_clean = stem_clean.trim().trim_matches(|c: char| c == '。' && false).trim().to_string();
    let mut qtype = explicit_type.or(inline_type).or(section_type).unwrap_or("short");

    // 选项提取：只有明确是填空/判断/简答时才不尝试拆分
    let mut opts: Vec<String> = Vec::new();
    let explicitly_non_choice = section_type == Some("short") || explicit_type == Some("short") || inline_type == Some("short")
        || section_type == Some("blank") || explicit_type == Some("blank") || inline_type == Some("blank")
        || section_type == Some("tf") || explicit_type == Some("tf") || inline_type == Some("tf");
    if !explicitly_non_choice {
        let (new_stem, parsed_opts) = split_options(&stem_clean);
        if parsed_opts.len() >= 2 {
            stem_clean = new_stem;
            opts = parsed_opts;
            qtype = "choice";
        }
    }

    // 没有选项时，若题型来自行内标记为 choice，但正文本身没有选项 -> 保持原样
    let mut ans: Option<Value> = None;
    let mut out_ans_text = ans_text.trim().to_string();
    match qtype {
        "choice" if opts.len() >= 2 => {
            if let Some(idx) = parse_choice_answer(&out_ans_text, opts.len()) {
                ans = Some(json!(idx));
                let letter = (b'A' + idx as u8) as char;
                if !out_ans_text.to_uppercase().starts_with(letter) {
                    out_ans_text = letter.to_string();
                }
            }
        }
        "tf" => {
            if let Some(b) = normalize_tf(&out_ans_text) {
                ans = Some(json!(b));
                out_ans_text = if b { "对".into() } else { "错".into() };
            }
        }
        _ => {}
    }

    if stem_clean.trim().is_empty() && out_ans_text.is_empty() { return None; }
    if stem_clean.trim().chars().count() < 1 { return None; }
    if stem_clean.starts_with("得分") || stem_clean.starts_with("作业时间") { return None; }

    let mut out = Map::new();
    out.insert("type".into(), json!(qtype));
    out.insert("stem".into(), json!(if qtype == "tf" && !stem_clean.contains("（对/错）") && !stem_clean.contains("(对/错)") && !stem_clean.to_lowercase().contains("判断题") && stem_clean.ends_with('。') {
        stem_clean.clone()
    } else { stem_clean.clone() }));
    out.insert("opts".into(), json!(opts));
    out.insert("ans".into(), ans.unwrap_or(Value::Null));
    out.insert("ansText".into(), json!(out_ans_text));
    out.insert("exp".into(), json!(exp_text));
    out.insert("section".into(), json!(section_type.or(explicit_type).unwrap_or("")));
    if code_like { out.insert("hasCode".into(), json!(true)); }
    Some(Value::Object(out))
}

fn collapse_blank_lines(s: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut blank = false;
    for line in s.lines() {
        let t = line.trim_end();
        if t.trim().is_empty() {
            if !blank && !out.is_empty() { out.push(String::new()); }
            blank = true;
        } else {
            out.push(t.to_string());
            blank = false;
        }
    }
    while out.last().map(|x| x.is_empty()).unwrap_or(false) { out.pop(); }
    out.join("\n").trim().to_string()
}

/// 核心：把纯文本切成题目并解析。
pub fn parse_questions_from_text(raw: &str) -> Vec<Value> {
    let normalized = normalize_text(raw);
    let lines: Vec<String> = normalized.lines().map(|l| l.to_string()).collect();
    let mut raw_questions: Vec<RawQuestion> = Vec::new();
    let mut current: Option<RawQuestion> = None;
    let mut section_type: Option<&'static str> = None;
    let mut expected: u32 = 1;
    let mut last_num: Option<u32> = None;

    let finalize = |cur: Option<RawQuestion>, out: &mut Vec<RawQuestion>| {
        if let Some(q) = cur {
            if !q.lines.iter().all(|l| l.trim().is_empty()) { out.push(q); }
        }
    };

    for raw_line in &lines {
        let line = raw_line.trim_end();
        if line.trim().is_empty() {
            if let Some(cur) = current.as_mut() {
                if !cur.lines.last().map(|x: &String| x.trim().is_empty()).unwrap_or(true) {
                    cur.lines.push(String::new());
                }
            }
            continue;
        }
        if let Some(st) = section_type_of(line) {
            finalize(current.take(), &mut raw_questions);
            section_type = Some(st);
            expected = 1;
            last_num = None;
            continue;
        }
        if let Some((num, rest, explicit)) = question_start_info(line) {
            let accept = match current.as_ref() {
                None => true,
                Some(cur) => {
                    if explicit.is_some() {
                        num != cur.number || num == cur.number + 1
                    } else {
                        num == last_num.unwrap_or(0) + 1 || (num == 1 && cur.lines.iter().any(|l| !l.trim().is_empty()))
                    }
                }
            };
            if accept {
                finalize(current.take(), &mut raw_questions);
                let mut new_lines: Vec<String> = Vec::new();
                if !rest.trim().is_empty() {
                    // 显式“第 N 题 · 解答题”：题型行本身不算题干
                    if !(explicit.is_some() && rest.trim().chars().count() <= 8) {
                        new_lines.push(rest.trim().to_string());
                    }
                }
                current = Some(RawQuestion { number: num, section_type: explicit.or(section_type), explicit_type: explicit, lines: new_lines });
                last_num = Some(num);
                expected = num + 1;
                continue;
            }
        }
        if let Some(cur) = current.as_mut() {
            cur.lines.push(line.trim().to_string());
        }
    }
    finalize(current.take(), &mut raw_questions);
    let _ = expected;

    let mut out: Vec<Value> = Vec::new();
    let mut seen_stems: HashSet<String> = HashSet::new();
    for rq in raw_questions {
        if let Some(q) = parse_block(&rq.lines, rq.section_type, rq.explicit_type) {
            let key = q.get("stem").and_then(|x| x.as_str()).unwrap_or("").trim().to_lowercase();
            if key.is_empty() { continue; }
            if seen_stems.contains(&key) { continue; }
            // 标题/说明误识别：题干过短且没有选项/答案
            let has_content = q.get("opts").and_then(|x| x.as_array()).map(|a| !a.is_empty()).unwrap_or(false)
                || q.get("ans").map(|x| !x.is_null()).unwrap_or(false)
                || q.get("ansText").and_then(|x| x.as_str()).map(|s| !s.trim().is_empty()).unwrap_or(false);
            if key.chars().count() < 3 && !has_content { continue; }
            seen_stems.insert(key);
            out.push(q);
        }
    }
    out
}

fn decode_basic_entities(s: &str) -> String {
    let mut out = s
        .replace("&nbsp;", " ")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&#39;", "'");
    let _ = &mut out;
    // 数字实体
    if let Ok(re) = Regex::new(r"&#(x[0-9a-fA-F]+|\d+);") {
        out = re.replace_all(&out, |caps: &regex::Captures| {
            let raw = caps.get(1).map(|m| m.as_str()).unwrap_or("");
            let code = if let Some(h) = raw.strip_prefix('x') { u32::from_str_radix(h, 16).ok() } else { raw.parse::<u32>().ok() };
            code.and_then(char::from_u32).map(|c| c.to_string()).unwrap_or_default()
        }).to_string();
    }
    out.replace("&amp;", "&")
}

fn strip_script_style(html: &str) -> String {
    let mut out = html.to_string();
    for tag in ["script", "style", "noscript", "svg"] {
        let pat = format!(r"(?is)<{tag}\b[^>]*>.*?</{tag}\s*>");
        if let Ok(re) = Regex::new(&pat) { out = re.replace_all(&out, " ").to_string(); }
    }
    out
}

pub fn html_to_text(html: &str) -> String {
    let mut s = strip_script_style(html);
    // 常见块级标签前后换行
    if let Ok(re) = Regex::new(r"(?i)</?(?:p|div|br|li|ul|ol|tr|table|h[1-6]|section|article|header|footer|blockquote|pre|dt|dd|dl)[^>]*>") {
        s = re.replace_all(&s, "\n").to_string();
    }
    if let Ok(re) = Regex::new(r"(?i)</?(?:td|th)[^>]*>") {
        s = re.replace_all(&s, " ").to_string();
    }
    if let Ok(re) = Regex::new(r"(?s)<[^>]+>") {
        s = re.replace_all(&s, "").to_string();
    }
    let s = decode_basic_entities(&s);
    let mut lines: Vec<String> = Vec::new();
    let mut blank = false;
    for line in s.lines() {
        let t = Regex::new(r"[ \t]+").unwrap().replace_all(line.trim(), " ").to_string();
        if t.is_empty() {
            if !blank && !lines.is_empty() { lines.push(String::new()); }
            blank = true;
        } else {
            lines.push(t);
            blank = false;
        }
    }
    while lines.last().map(|x| x.is_empty()).unwrap_or(false) { lines.pop(); }
    lines.join("\n")
}

fn extract_embedded_json_questions(html: &str) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    let re_script = Regex::new(r"(?is)<script\b[^>]*>(.*?)</script\s*>").unwrap();
    for c in re_script.captures_iter(html) {
        let body = c.get(1).map(|m| m.as_str()).unwrap_or("").trim();
        if body.is_empty() || body.len() > 6 * 1024 * 1024 { continue; }
        let mut candidates: Vec<&str> = Vec::new();
        candidates.push(body);
        // window.__INITIAL_STATE__ = {...}; 之类
        if let (Some(start), Some(end)) = (body.find('{'), body.rfind('}')) {
            if end > start { candidates.push(&body[start..=end]); }
        }
        if let (Some(start), Some(end)) = (body.find('['), body.rfind(']')) {
            if end > start { candidates.push(&body[start..=end]); }
        }
        for cand in candidates {
            if let Ok(v) = serde_json::from_str::<Value>(cand) {
                let qs = questions_from_json(&v);
                if !qs.is_empty() { out.extend(qs); break; }
            }
        }
    }
    dedup_questions(out)
}

fn dedup_questions(qs: Vec<Value>) -> Vec<Value> {
    let mut seen: HashSet<String> = HashSet::new();
    let mut out = Vec::new();
    for q in qs {
        let key = q.get("stem").and_then(|x| x.as_str()).unwrap_or("").trim().to_lowercase();
        if key.is_empty() || seen.contains(&key) { continue; }
        seen.insert(key);
        out.push(q);
    }
    out
}

fn parse_html_document(html: &str) -> (String, Vec<Value>) {
    let text = html_to_text(html);
    let mut qs = parse_questions_from_text(&text);
    let embedded = extract_embedded_json_questions(html);
    if embedded.len() > qs.len() {
        qs = embedded;
    }
    (text, qs)
}

fn make_draft(mut title: String, course: String, platform: &str, source: &str, format: &str, text_len: usize, due: String, questions: Vec<Value>, warnings: Vec<String>) -> Value {
    if title.trim().is_empty() { title = "未命名作业".into(); }
    let mut warnings = warnings;
    if questions.is_empty() {
        warnings.push("没有识别到题目。支持“1. 题干”“第1题”等题号格式；可以先检查原文，或改用手动粘贴整理题面。".into());
    }
    json!({
        "title": title,
        "course": course,
        "platform": platform,
        "platformName": platform_name(platform),
        "source": source,
        "format": format,
        "dueDate": due,
        "textLength": text_len,
        "warnings": warnings,
        "questions": questions,
    })
}

fn parse_plain_with_meta(text: &str, format: &str, platform: &str, source: &str, title_hint: &str, course_hint: &str) -> Value {
    let normalized = normalize_text(text);
    let lines: Vec<String> = normalized.lines().map(|l| l.to_string()).collect();
    let qs = parse_questions_from_text(&normalized);
    let detected = detect_title(&lines, title_hint);
    let title = if detected == "未命名作业" || detected.trim().is_empty() { title_hint.to_string() } else { detected };
    // 文件名/标题提示更像正式标题时，若检测到的只是“第1次作业”也可保留；由用户预览修改
    let title = if title.trim().is_empty() { "未命名作业".into() } else { title };
    let course = if !course_hint.trim().is_empty() { course_hint.to_string() } else { guess_course(&format!("{} {} {}", title_hint, source, title)) };
    let due = detect_due_date(&normalized);
    let text_len = normalized.chars().filter(|c| !c.is_whitespace()).count();
    make_draft(title, course, platform, source, format, text_len, due, qs, Vec::new())
}

pub fn parse_text_draft(text: &str, title_hint: &str) -> Result<Value, String> {
    if text.trim().is_empty() { return Err("粘贴内容为空，先粘贴作业题面".into()); }
    if text.len() > MAX_FILE_BYTES { return Err("文本过大（超过 24MB），请分次粘贴".into()); }
    let mut draft = parse_plain_with_meta(text, "text", "text", "手动粘贴", title_hint, "");
    if draft.get("title").and_then(|x| x.as_str()) == Some("未命名作业") && !title_hint.trim().is_empty() {
        draft["title"] = json!(title_hint.trim());
    }
    Ok(draft)
}

fn extract_docx(bytes: &[u8]) -> Result<String, String> {
    let cursor = Cursor::new(bytes);
    let mut zip = zip::ZipArchive::new(cursor).map_err(|_| "不是有效的 docx 文档（无法解压）".to_string())?;
    let mut xml = String::new();
    {
        let mut f = zip.by_name("word/document.xml").map_err(|_| "docx 缺少 word/document.xml，可能已损坏或不是 Word 文档".to_string())?;
        f.read_to_string(&mut xml).map_err(|e| format!("读取 docx 正文失败: {e}"))?;
    }
    let mut reader = Reader::from_reader(xml.as_bytes());
    reader.config_mut().trim_text(false);
    let mut out = String::new();
    let mut in_text = false;
    let mut buf = Vec::new();
    loop {
        buf.clear();
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                let name = e.name();
                let local = name.local_name();
                if local.as_ref() == "t" { in_text = true; }
            }
            Ok(Event::Empty(e)) => {
                let name = e.name();
                let local = name.local_name();
                if local.as_ref() == "tab" || local.as_ref() == "br" || local.as_ref() == "cr" {
                    if in_text { out.push(' '); } else { out.push('\n'); }
                }
            }
            Ok(Event::Text(e)) => {
                if in_text {
                    let raw = e.xml10_content();
                    let txt = quick_xml::escape::unescape(&raw).map(|c| c.into_owned()).unwrap_or_else(|_| raw.to_string());
                    out.push_str(&txt);
                }
            }
            Ok(Event::GeneralRef(e)) => {
                if in_text {
                    if let Ok(Some(ch)) = e.resolve_char_ref() {
                        out.push(ch);
                    } else if let Some(s) = quick_xml::escape::resolve_predefined_entity(e.as_ref()) {
                        out.push_str(s);
                    }
                }
            }
            Ok(Event::CData(e)) => {
                if in_text { out.push_str(e.as_ref()); }
            }
            Ok(Event::End(e)) => {
                let name = e.name();
                let local = name.local_name();
                if local.as_ref() == "t" { in_text = false; }
                if local.as_ref() == "p" {
                    if !out.ends_with('\n') { out.push('\n'); }
                }
                if local.as_ref() == "tr" || local.as_ref() == "tc" {
                    if !out.ends_with('\n') { out.push('\n'); }
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(format!("解析 docx 失败: {e}")),
            _ => {}
        }
    }
    // 去重连续空行
    let mut cleaned = String::new();
    let mut last_blank = false;
    for line in out.lines() {
        let t = line.trim_end();
        if t.trim().is_empty() {
            if !last_blank { cleaned.push('\n'); }
            last_blank = true;
        } else {
            cleaned.push_str(t);
            cleaned.push('\n');
            last_blank = false;
        }
    }
    if cleaned.trim().is_empty() { return Err("docx 里没有可读取的文字内容".into()); }
    Ok(cleaned)
}

// ---------------- PDF ----------------

fn is_pdf_ws(b: u8) -> bool { matches!(b, b' ' | b'\t' | b'\r' | b'\n' | 0x0c | 0x00) }

fn extract_pdf_streams(bytes: &[u8]) -> Vec<Vec<u8>> {
    let mut out: Vec<Vec<u8>> = Vec::new();
    let mut i = 0usize;
    while i + 6 < bytes.len() {
        let Some(pos) = find_bytes(&bytes[i..], b"stream") else { break; };
        let mut p = i + pos + 6;
        // 关键字必须是独立的（前面为空白/换行）
        if p < bytes.len() && bytes[p] == b'\r' { p += 1; }
        if p < bytes.len() && bytes[p] == b'\n' { p += 1; }
        let Some(end_rel) = find_bytes(&bytes[p..], b"endstream") else { break; };
        let end = p + end_rel;
        let mut data = &bytes[p..end];
        while data.last().map(|b| *b == b'\n' || *b == b'\r').unwrap_or(false) { data = &data[..data.len() - 1]; }
        if !data.is_empty() {
            let mut decoder = ZlibDecoder::new(data);
            let mut decoded = Vec::new();
            if decoder.read_to_end(&mut decoded).is_ok() && !decoded.is_empty() {
                out.push(decoded);
            } else {
                out.push(data.to_vec());
            }
        }
        i = end + 9;
        if out.len() > 4000 { break; }
    }
    out
}

fn find_bytes(hay: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || hay.len() < needle.len() { return None; }
    hay.windows(needle.len()).position(|w| w == needle)
}

fn hex_to_bytes(s: &str) -> Vec<u8> {
    let clean: String = s.chars().filter(|c| c.is_ascii_hexdigit()).collect();
    let mut out = Vec::new();
    let bytes = clean.as_bytes();
    let mut i = 0;
    while i + 1 < bytes.len() {
        let hi = (bytes[i] as char).to_digit(16).unwrap_or(0) as u8;
        let lo = (bytes[i + 1] as char).to_digit(16).unwrap_or(0) as u8;
        out.push((hi << 4) | lo);
        i += 2;
    }
    if bytes.len() % 2 == 1 && i < bytes.len() {
        let hi = (bytes[i] as char).to_digit(16).unwrap_or(0) as u8;
        out.push(hi << 4);
    }
    out
}

fn utf16be_to_string(bytes: &[u8]) -> String {
    let mut units = Vec::new();
    for pair in bytes.chunks(2) {
        if pair.len() == 2 { units.push(u16::from_be_bytes([pair[0], pair[1]])); }
    }
    String::from_utf16_lossy(&units)
}

fn parse_cmap(stream: &str, map: &mut HashMap<String, String>) {
    if !stream.contains("beginbfchar") && !stream.contains("beginbfrange") { return; }
    if let Ok(re_block) = Regex::new(r"(?s)beginbfchar(.*?)endbfchar") {
        for blk in re_block.captures_iter(stream) {
            let body = blk.get(1).map(|m| m.as_str()).unwrap_or("");
            if let Ok(re_pair) = Regex::new(r"<([0-9A-Fa-f]+)>\s*<([0-9A-Fa-f]+)>") {
                for c in re_pair.captures_iter(body) {
                    let k = c.get(1).map(|m| m.as_str()).unwrap_or("").to_uppercase();
                    let bytes = hex_to_bytes(c.get(2).map(|m| m.as_str()).unwrap_or(""));
                    let v = utf16be_to_string(&bytes);
                    if !k.is_empty() && !v.is_empty() { map.insert(normalize_code_key(&k), v); }
                }
            }
        }
    }
    if let Ok(re_block) = Regex::new(r"(?s)beginbfrange(.*?)endbfrange") {
        for blk in re_block.captures_iter(stream) {
            let body = blk.get(1).map(|m| m.as_str()).unwrap_or("");
            if let Ok(re_range) = Regex::new(r"<([0-9A-Fa-f]+)>\s*<([0-9A-Fa-f]+)>\s*<([0-9A-Fa-f]+)>") {
                for c in re_range.captures_iter(body) {
                    let lo_s = c.get(1).map(|m| m.as_str()).unwrap_or("");
                    let hi_s = c.get(2).map(|m| m.as_str()).unwrap_or("");
                    let dst_s = c.get(3).map(|m| m.as_str()).unwrap_or("");
                    let width = lo_s.len();
                    let Ok(lo) = u32::from_str_radix(lo_s, 16) else { continue; };
                    let Ok(hi) = u32::from_str_radix(hi_s, 16) else { continue; };
                    let Ok(dst) = u32::from_str_radix(dst_s, 16) else { continue; };
                    if hi < lo || hi - lo > 5000 { continue; }
                    for off in 0..=(hi - lo) {
                        let key = format!("{:0width$X}", lo + off, width = width);
                        let code = dst + off;
                        if let Some(ch) = char::from_u32(code) {
                            map.insert(normalize_code_key(&key), ch.to_string());
                        }
                    }
                }
            }
            if let Ok(re_arr) = Regex::new(r"<([0-9A-Fa-f]+)>\s*<([0-9A-Fa-f]+)>\s*\[([^\]]*)\]") {
                for c in re_arr.captures_iter(body) {
                    let lo_s = c.get(1).map(|m| m.as_str()).unwrap_or("");
                    let hi_s = c.get(2).map(|m| m.as_str()).unwrap_or("");
                    let list = c.get(3).map(|m| m.as_str()).unwrap_or("");
                    let Ok(lo) = u32::from_str_radix(lo_s, 16) else { continue; };
                    let Ok(hi) = u32::from_str_radix(hi_s, 16) else { continue; };
                    if hi < lo || hi - lo > 2000 { continue; }
                    let vals: Vec<String> = Regex::new(r"<([0-9A-Fa-f]+)>").unwrap().captures_iter(list)
                        .filter_map(|x| x.get(1).map(|m| m.as_str().to_string())).collect();
                    let width = lo_s.len();
                    for (off, val) in vals.iter().enumerate() {
                        if (lo as usize) + off > hi as usize { break; }
                        let key = format!("{:0width$X}", lo as usize + off, width = width);
                        let v = utf16be_to_string(&hex_to_bytes(val));
                        if !v.is_empty() { map.insert(normalize_code_key(&key), v); }
                    }
                }
            }
        }
    }
}

fn normalize_code_key(k: &str) -> String {
    let up = k.to_uppercase();
    let trimmed = up.trim_start_matches('0');
    if trimmed.is_empty() { "0".into() } else { trimmed.to_string() }
}

fn decode_pdf_bytes(bytes: &[u8], cmap: &HashMap<String, String>) -> String {
    if bytes.is_empty() { return String::new(); }
    if bytes.len() >= 2 && bytes[0] == 0xFE && bytes[1] == 0xFF {
        return utf16be_to_string(&bytes[2..]);
    }
    // 先尝试双字节码（CJK 常见）
    if !cmap.is_empty() && bytes.len() >= 2 && bytes.len() % 2 == 0 {
        let mut ok = true;
        let mut out = String::new();
        for pair in bytes.chunks(2) {
            let key = format!("{:02X}{:02X}", pair[0], pair[1]);
            if let Some(v) = cmap.get(&normalize_code_key(&key)) {
                out.push_str(v);
            } else {
                // 可能是 1 字节编码混排，尝试单字节
                let k1 = normalize_code_key(&key[..2]);
                let k2 = normalize_code_key(&key[2..]);
                if let (Some(a), Some(b)) = (cmap.get(&k1), cmap.get(&k2)) {
                    out.push_str(a); out.push_str(b);
                } else { ok = false; break; }
            }
        }
        if ok && !out.is_empty() { return out; }
    }
    if !cmap.is_empty() {
        let mut out = String::new();
        let mut mapped = 0usize;
        for b in bytes {
            let key = format!("{:02X}", b);
            if let Some(v) = cmap.get(&normalize_code_key(&key)) { out.push_str(v); mapped += 1; }
            else { out.push(*b as char); }
        }
        if mapped > 0 { return out; }
    }
    String::from_utf8_lossy(bytes).to_string()
}

fn unescape_pdf_literal(raw: &str) -> Vec<u8> {
    let mut out = Vec::new();
    let bytes = raw.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b != b'\\' {
            out.push(b);
            i += 1;
            continue;
        }
        i += 1;
        if i >= bytes.len() { break; }
        match bytes[i] {
            b'n' => { out.push(b'\n'); i += 1; }
            b'r' => { out.push(b'\r'); i += 1; }
            b't' => { out.push(b'\t'); i += 1; }
            b'b' => { out.push(8); i += 1; }
            b'f' => { out.push(12); i += 1; }
            b'(' => { out.push(b'('); i += 1; }
            b')' => { out.push(b')'); i += 1; }
            b'\\' => { out.push(b'\\'); i += 1; }
            b'\r' | b'\n' => {
                if bytes[i] == b'\r' && i + 1 < bytes.len() && bytes[i + 1] == b'\n' { i += 1; }
                i += 1;
            }
            c if (b'0'..=b'7').contains(&c) => {
                let mut val = 0u32;
                let mut n = 0;
                while i < bytes.len() && n < 3 && (b'0'..=b'7').contains(&bytes[i]) {
                    val = val * 8 + (bytes[i] - b'0') as u32;
                    i += 1; n += 1;
                }
                out.push((val & 0xff) as u8);
            }
            c => { out.push(c); i += 1; }
        }
    }
    out
}

#[derive(Debug)]
enum PdfTok {
    Str(Vec<u8>),
    ArrStart,
    ArrEnd,
    Op(String),
    Num(f32),
}

fn tokenize_pdf_content(src: &[u8]) -> Vec<PdfTok> {
    let mut toks = Vec::new();
    let mut i = 0usize;
    while i < src.len() {
        let b = src[i];
        if is_pdf_ws(b) { i += 1; continue; }
        if b == b'%' {
            while i < src.len() && src[i] != b'\n' && src[i] != b'\r' { i += 1; }
            continue;
        }
        if b == b'(' {
            let mut depth = 1usize; i += 1;
            let start = i;
            let mut raw = String::new();
            while i < src.len() && depth > 0 {
                let c = src[i];
                if c == b'\\' && i + 1 < src.len() {
                    raw.push('\\'); raw.push(src[i + 1] as char); i += 2; continue;
                }
                if c == b'(' { depth += 1; }
                if c == b')' { depth -= 1; if depth == 0 { i += 1; break; } }
                raw.push(c as char);
                i += 1;
            }
            let _ = start;
            toks.push(PdfTok::Str(unescape_pdf_literal(&raw)));
            continue;
        }
        if b == b'<' && i + 1 < src.len() && src[i + 1] != b'<' {
            i += 1;
            let start = i;
            while i < src.len() && src[i] != b'>' { i += 1; }
            let hex = String::from_utf8_lossy(&src[start..i]).to_string();
            let _ = &mut i;
            if i < src.len() { i += 1; }
            toks.push(PdfTok::Str(hex_to_bytes(&hex)));
            continue;
        }
        if b == b'<' && i + 1 < src.len() && src[i + 1] == b'<' {
            if i + 3 < src.len() && src[i + 2] == b'>' && src[i + 3] == b'>' { i += 4; } else { i += 2; }
            continue;
        }
        if b == b'>' && i + 1 < src.len() && src[i + 1] == b'>' { i += 2; continue; }
        if b == b'[' { toks.push(PdfTok::ArrStart); i += 1; continue; }
        if b == b']' { toks.push(PdfTok::ArrEnd); i += 1; continue; }
        if b == b'/' {
            i += 1;
            while i < src.len() && !is_pdf_ws(src[i]) && !b"[]()<>/{}".contains(&src[i]) { i += 1; }
            continue;
        }
        if b.is_ascii_digit() || b == b'-' || b == b'+' || b == b'.' {
            let start = i;
            while i < src.len() && (src[i].is_ascii_digit() || matches!(src[i], b'-' | b'+' | b'.')) { i += 1; }
            let s = String::from_utf8_lossy(&src[start..i]);
            if let Ok(n) = s.parse::<f32>() { toks.push(PdfTok::Num(n)); }
            continue;
        }
        if b.is_ascii_alphabetic() || matches!(b, b'\'' | b'"' | b'*') {
            let start = i;
            i += 1;
            while i < src.len() && (src[i].is_ascii_alphabetic() || src[i] == b'*' || src[i] == b'\'') { i += 1; }
            let op = String::from_utf8_lossy(&src[start..i]).to_string();
            toks.push(PdfTok::Op(op));
            continue;
        }
        i += 1;
    }
    toks
}

fn extract_text_from_content(src: &[u8], cmap: &HashMap<String, String>, out: &mut String) {
    let toks = tokenize_pdf_content(src);
    let mut pending: Vec<Vec<u8>> = Vec::new();
    let mut in_array = false;
    let mut last_was_text_op = false;
    let mut newline = |out: &mut String| { if !out.ends_with('\n') { out.push('\n'); } };
    for tok in toks {
        match tok {
            PdfTok::Str(b) => {
                pending.push(b);
            }
            PdfTok::ArrStart => { in_array = true; }
            PdfTok::ArrEnd => { in_array = false; }
            PdfTok::Num(_) => {}
            PdfTok::Op(op) => {
                match op.as_str() {
                    "Tj" | "TJ" => {
                        if !last_was_text_op { /* 同一行内连续文字 */ }
                        for p in pending.drain(..) { out.push_str(&decode_pdf_bytes(&p, cmap)); }
                        last_was_text_op = true;
                    }
                    "'" | "\"" => {
                        newline(out);
                        for p in pending.drain(..) { out.push_str(&decode_pdf_bytes(&p, cmap)); }
                        last_was_text_op = true;
                    }
                    "T*" | "Td" | "TD" => {
                        if !pending.is_empty() {
                            for p in pending.drain(..) { out.push_str(&decode_pdf_bytes(&p, cmap)); }
                        }
                        newline(out);
                        last_was_text_op = false;
                    }
                    "Tm" => {
                        if !pending.is_empty() {
                            for p in pending.drain(..) { out.push_str(&decode_pdf_bytes(&p, cmap)); }
                        }
                        newline(out);
                        last_was_text_op = false;
                    }
                    "BT" => { last_was_text_op = false; }
                    "ET" => {
                        if !pending.is_empty() {
                            for p in pending.drain(..) { out.push_str(&decode_pdf_bytes(&p, cmap)); }
                        }
                        newline(out);
                        last_was_text_op = false;
                    }
                    _ => {
                        let _ = in_array;
                    }
                }
            }
        }
    }
    for p in pending.drain(..) { out.push_str(&decode_pdf_bytes(&p, cmap)); }
}

fn pdf_text(bytes: &[u8]) -> String {
    let streams = extract_pdf_streams(bytes);
    let mut cmap: HashMap<String, String> = HashMap::new();
    for s in &streams {
        let text = String::from_utf8_lossy(s);
        parse_cmap(&text, &mut cmap);
    }
    let mut out = String::new();
    for s in &streams {
        let lossy = String::from_utf8_lossy(s);
        if lossy.contains("BT") && (lossy.contains("Tj") || lossy.contains("TJ") || lossy.contains("T*")) && !lossy.contains("beginbfchar") && !lossy.contains("beginbfrange") {
            extract_text_from_content(s, &cmap, &mut out);
            out.push('\n');
        }
    }
    // 清理控制字符与多余空行
    let cleaned: String = out.chars().map(|c| if c == '\n' || c == '\t' { c } else if (c as u32) < 32 { ' ' } else { c }).collect();
    collapse_blank_lines(&cleaned)
}

fn extract_pdf(bytes: &[u8]) -> Result<String, String> {
    if bytes.len() < 5 || !bytes.starts_with(b"%PDF-") {
        return Err("不是有效的 PDF 文件".into());
    }
    let text = pdf_text(bytes);
    let meaningful = text.chars().filter(|c| !c.is_whitespace() && !c.is_control()).count();
    if meaningful < 8 {
        return Err("这个 PDF 没有可提取的文字层（可能是扫描版/图片版课件）。可以复制题面文字后用「粘贴文本」，或在平台导出文字版后导入。".into());
    }
    Ok(text)
}

// ---------------- JSON / HAR ----------------

fn val_to_string(v: &Value) -> String {
    match v {
        Value::String(s) => s.trim().to_string(),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        Value::Array(arr) => arr.iter().map(val_to_string).filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n"),
        Value::Object(map) => {
            for k in ["text", "content", "value", "label", "title", "body", "answer", "name"] {
                if let Some(x) = map.get(k) {
                    let s = val_to_string(x);
                    if !s.trim().is_empty() { return s; }
                }
            }
            String::new()
        }
        Value::Null => String::new(),
    }
}

fn maybe_strip_html(v: &Value) -> String {
    let s = match v {
        Value::String(s) => s.clone(),
        Value::Array(arr) => arr.iter().map(maybe_strip_html).filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" "),
        Value::Object(map) => {
            for k in ["text", "content", "value", "title", "body", "stem", "question"] {
                if let Some(x) = map.get(k) {
                    let t = maybe_strip_html(x);
                    if !t.trim().is_empty() { return t; }
                }
            }
            return String::new();
        }
        _ => val_to_string(v),
    };
    if s.contains('<') && s.contains('>') { html_to_text(&s) } else { decode_basic_entities(&s) }
}

fn get_first<'a>(map: &'a Map<String, Value>, keys: &[&str]) -> Option<&'a Value> {
    for k in keys {
        if let Some(v) = map.get(*k) {
            if !v.is_null() { return Some(v); }
        }
    }
    None
}

fn json_options(v: &Value) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut push_opt = |raw: String, idx: usize| {
        let mut s = raw.trim().to_string();
        if s.is_empty() { return; }
        let letter = (b'A' + idx as u8) as char;
        // 去掉选项自身带的 "A." / "A、" 前缀
        if let Ok(re) = Regex::new(&format!(r"(?i)^\s*[（(]?{}\s*[)）]?\s*[.．、:：]\s*", letter)) {
            s = re.replace(&s, "").trim().to_string();
        }
        out.push(s);
    };
    match v {
        Value::Array(arr) => {
            for (i, item) in arr.iter().enumerate() {
                let s = match item {
                    Value::Object(m) => {
                        if let Some(contents) = m.get("Contents").or_else(|| m.get("contents")) {
                            maybe_strip_html(contents)
                        } else if let Some(label) = m.get("Label").or_else(|| m.get("label")) {
                            let text = maybe_strip_html(get_first(m, &["Text", "text", "title", "content", "value"]).unwrap_or(&Value::Null));
                            let _ = label;
                            text
                        } else {
                            maybe_strip_html(item)
                        }
                    }
                    _ => maybe_strip_html(item),
                };
                push_opt(s, i);
            }
        }
        Value::Object(map) => {
            // {"A": "...", "B": "..."}
            for (i, letter) in ['A', 'B', 'C', 'D', 'E', 'F', 'G', 'H'].iter().enumerate() {
                let k1 = letter.to_string();
                let k2 = letter.to_ascii_lowercase().to_string();
                if let Some(x) = map.get(&k1).or_else(|| map.get(&k2)) {
                    push_opt(maybe_strip_html(x), i);
                }
            }
        }
        _ => {}
    }
    out
}

fn json_answer_value(m: &Map<String, Value>) -> Option<Value> {
    get_first(m, &["answer", "correctAnswer", "correct_answer", "standardAnswer", "standard_answer", "rightAnswer", "right_answer", "ans", "answerText", "answer_text", "参考答案", "正确答案", "答案"]).cloned()
}

fn json_object_to_question(map: &Map<String, Value>) -> Option<Value> {
    let stem_val = get_first(map, &["stem", "questionStem", "question_stem", "questionTitle", "question_title", "problemBody", "problem_body", "questionContent", "question_content", "question", "topic", "content", "body", "title"]);
    let mut stem = match stem_val { Some(v) => maybe_strip_html(v), None => String::new() };
    // 过滤明显不是题目的对象（课程、章节等）除非带选项/答案
    let opts_val = get_first(map, &["opts", "options", "choices", "optionList", "option_list", "Bullets", "bullets", "选项"]);
    let type_val = get_first(map, &["type", "questionType", "question_type", "qtype", "titleType", "title_type", "题型"]);
    let ans_val = json_answer_value(map);
    let has_answer = ans_val.as_ref().map(|v| !v.is_null() && val_to_string(v).trim().len() > 0).unwrap_or(false);
    let mut opts = opts_val.map(json_options).unwrap_or_default();
    let mut type_str = type_val.map(val_to_string).unwrap_or_default();

    // 有些接口把选项放在 optionA/optionB... 或 A/B/C/D 字段
    if opts.is_empty() {
        let mut collected = Vec::new();
        for key in ["optionA", "optionB", "optionC", "optionD", "optionE", "optionF", "option_a", "option_b", "option_c", "option_d"] {
            if let Some(v) = map.get(key) {
                let s = maybe_strip_html(v);
                if !s.trim().is_empty() { collected.push(s); }
            }
        }
        if collected.len() >= 2 { opts = collected; }
    }

    // 明确的结构特征才当作题目
    let has_question_keys = ["stem", "questionStem", "question_stem", "questionTitle", "question_title", "problemBody", "problem_body", "questionContent", "options", "opts", "choices", "correctAnswer", "answer"].iter().any(|k| map.contains_key(*k));
    if !has_question_keys && opts.len() < 2 { return None; }
    if !has_question_keys && has_answer && type_str.is_empty() { return None; }
    if opts.len() < 2 && !has_answer && type_str.is_empty() { return None; }
    if stem.trim().is_empty() { return None; }
    // 题干像整份作业的说明/标题且没有选项/明确题型/答案 → 忽略
    if stem.chars().count() > 8000 { stem = stem.chars().take(8000).collect(); }

    let mut t = type_from_word(&type_str).unwrap_or("short").to_string();
    if opts.len() >= 2 && (t == "short" || t == "blank") && type_str.is_empty() { t = "choice".into(); }
    if opts.len() >= 2 && (type_str.to_lowercase().contains("single") || type_str.to_lowercase().contains("multi") || type_str.contains("选择") || type_str.contains("单选") || type_str.contains("多选")) {
        t = "choice".into();
    }
    if type_str.contains("判断") || type_str.to_lowercase().contains("judge") || type_str.eq_ignore_ascii_case("tf") { t = "tf".into(); }
    if type_str.contains("填空") || type_str.to_lowercase().contains("fill") || type_str.to_lowercase().contains("blank") { t = "blank".into(); }
    if (type_str.to_lowercase().contains("essay") || type_str.contains("简答") || type_str.contains("问答") || type_str.contains("解答") || type_str.contains("编程") || type_str.contains("计算")) && opts.len() < 2 {
        t = "short".into();
    }

    let (mut ans, mut ans_text) = (Value::Null, String::new());
    if let Some(av) = ans_val {
        match t.as_str() {
            "choice" if opts.len() >= 2 => {
                let mut idx: Option<usize> = None;
                match &av {
                    Value::Number(n) => {
                        if let Some(i) = n.as_u64() { if (i as usize) < opts.len() { idx = Some(i as usize); } }
                    }
                    Value::Array(arr) => {
                        // 多选：取第一个匹配；不支持多选时至少保留文本
                        if let Some(first) = arr.first() { idx = parse_choice_answer(&val_to_string(first), opts.len()); }
                    }
                    Value::String(s) => {
                        idx = parse_choice_answer(s, opts.len());
                        if idx.is_none() {
                            // 选项文本完全匹配
                            if let Some(pos) = opts.iter().position(|o| o.trim() == s.trim()) { idx = Some(pos); }
                        }
                    }
                    _ => {}
                }
                if let Some(i) = idx {
                    ans = json!(i);
                    ans_text = ((b'A' + i as u8) as char).to_string();
                    if let Some(s) = av.as_str() { if s.trim().chars().count() > 2 { ans_text = s.trim().to_string(); } }
                } else {
                    ans_text = val_to_string(&av);
                }
            }
            "tf" => {
                let b = match &av {
                    Value::Bool(b) => Some(*b),
                    Value::Number(n) => n.as_i64().map(|x| x != 0),
                    Value::String(s) => normalize_tf(s),
                    _ => None,
                };
                if let Some(b) = b { ans = json!(b); ans_text = if b { "对".into() } else { "错".into() }; }
                else { ans_text = val_to_string(&av); }
            }
            _ => { ans_text = val_to_string(&av); }
        }
    }

    let exp_val = get_first(map, &["analysis", "explanation", "exp", "parse", "answerAnalysis", "answer_analysis", "解析", "分析"]);
    let exp = exp_val.map(maybe_strip_html).unwrap_or_default();
    let mut out = Map::new();
    out.insert("type".into(), json!(t));
    out.insert("stem".into(), json!(stem.trim()));
    out.insert("opts".into(), json!(if t == "choice" { opts } else { Vec::<String>::new() }));
    out.insert("ans".into(), ans);
    out.insert("ansText".into(), json!(ans_text.trim()));
    out.insert("exp".into(), json!(exp.trim()));
    out.insert("section".into(), json!(type_str.trim()));
    Some(Value::Object(out))
}

fn walk_json_questions(v: &Value, out: &mut Vec<Value>, depth: usize) {
    if depth > 24 { return; }
    match v {
        Value::Object(map) => {
            if let Some(q) = json_object_to_question(map) {
                out.push(q);
                return;
            }
            for (_, child) in map {
                walk_json_questions(child, out, depth + 1);
            }
        }
        Value::Array(arr) => {
            for child in arr {
                walk_json_questions(child, out, depth + 1);
            }
        }
        _ => {}
    }
}

pub fn questions_from_json(value: &Value) -> Vec<Value> {
    let mut out = Vec::new();
    walk_json_questions(value, &mut out, 0);
    dedup_questions(out)
}

fn extract_json_from_html_scripts(html: &str) -> Vec<Value> {
    let mut qs = extract_embedded_json_questions(html);
    if qs.is_empty() {
        let text = html_to_text(html);
        qs = parse_questions_from_text(&text);
    }
    qs
}

pub fn parse_remote_body(bytes: &[u8], platform: &str, source: &str, title_hint: &str) -> Result<Value, String> {
    let trimmed = bytes.iter().position(|b| !b.is_ascii_whitespace()).map(|i| &bytes[i..]).unwrap_or(bytes);
    if trimmed.is_empty() { return Err("平台返回了空内容".into()); }
    let text = String::from_utf8_lossy(trimmed).to_string();
    let source_label = source.chars().take(300).collect::<String>();
    if trimmed[0] == b'{' || trimmed[0] == b'[' {
        if let Ok(v) = serde_json::from_str::<Value>(&text) {
            let qs = questions_from_json(&v);
            let title = title_hint.to_string();
            let course = guess_course(title_hint);
            return Ok(make_draft(title, course, platform, &source_label, "json", text.len(), String::new(), qs, Vec::new()));
        }
    }
    if text.contains("<html") || text.contains("<body") || text.contains("<div") || text.contains("<p") || text.contains("<!DOCTYPE") {
        let (plain, mut qs) = parse_html_document(&text);
        if qs.is_empty() { qs = extract_json_from_html_scripts(&text); }
        let lines: Vec<String> = plain.lines().map(|l| l.to_string()).collect();
        let detected = detect_title(&lines, title_hint);
        let title = if detected == "未命名作业" { title_hint.to_string() } else { detected };
        let course = guess_course(&format!("{} {}", title_hint, title));
        let due = detect_due_date(&plain);
        return Ok(make_draft(title, course, platform, &source_label, "html", plain.len(), due, qs, Vec::new()));
    }
    let mut draft = parse_plain_with_meta(&text, "text", platform, &source_label, title_hint, "");
    Ok(draft)
}

fn parse_json_bytes(bytes: &[u8], platform: &str, source: &str, title_hint: &str) -> Result<Value, String> {
    let text = String::from_utf8_lossy(bytes);
    let v: Value = serde_json::from_str(&text).map_err(|e| format!("JSON 解析失败: {e}"))?;
    // HAR?
    if v.get("log").and_then(|l| l.get("entries")).is_some() {
        let mut qs: Vec<Value> = Vec::new();
        let mut texts = 0usize;
        if let Some(entries) = v.pointer("/log/entries").and_then(|x| x.as_array()) {
            for entry in entries {
                let url = entry.pointer("/request/url").and_then(|x| x.as_str()).unwrap_or("").to_string();
                let Some(content) = entry.pointer("/response/content") else { continue; };
                let mut body = content.get("text").and_then(|x| x.as_str()).unwrap_or("").to_string();
                if body.is_empty() { continue; }
                if content.get("encoding").and_then(|x| x.as_str()) == Some("base64") {
                    if let Ok(decoded) = decode_base64(&body) { body = String::from_utf8_lossy(&decoded).to_string(); }
                }
                let lower_url = url.to_lowercase();
                let likely = ["yuketang", "chaoxing", "unipus", "zhihuishu", "coursegrading", "question", "homework", "work", "quiz", "exam", "problem", "api"].iter().any(|k| lower_url.contains(k));
                if !likely && body.len() > 2_000_000 { continue; }
                texts += 1;
                if body.trim_start().starts_with('{') || body.trim_start().starts_with('[') {
                    if let Ok(j) = serde_json::from_str::<Value>(&body) {
                        let q = questions_from_json(&j);
                        if !q.is_empty() { qs.extend(q); continue; }
                    }
                }
                if body.contains("题干") || body.contains("单选题") || body.contains("【答案") || body.contains("question") || body.contains("stem") {
                    if body.contains("<div") || body.contains("<p") {
                        let (_, q) = parse_html_document(&body);
                        if !q.is_empty() { qs.extend(q); continue; }
                    }
                    let q = parse_questions_from_text(&html_to_text(&body));
                    if !q.is_empty() { qs.extend(q); }
                }
            }
        }
        let qs = dedup_questions(qs);
        let title = if title_hint.trim().is_empty() { "网页抓包作业".into() } else { title_hint.to_string() };
        let course = guess_course(&title);
        return Ok(make_draft(title, course, platform, source, "har", texts, String::new(), qs, Vec::new()));
    }
    let qs = questions_from_json(&v);
    let title = if title_hint.trim().is_empty() { "未命名作业".into() } else { title_hint.to_string() };
    let course = guess_course(&title);
    Ok(make_draft(title, course, platform, source, "json", text.len(), String::new(), qs, Vec::new()))
}

fn decode_base64(s: &str) -> Result<Vec<u8>, String> {
    use base64::Engine;
    let clean: String = s.chars().filter(|c| !c.is_whitespace()).collect();
    base64::engine::general_purpose::STANDARD.decode(clean.as_bytes()).map_err(|e| format!("base64 解码失败: {e}"))
}

pub fn parse_upload(file_name: &str, bytes: &[u8]) -> Result<Value, String> {
    if bytes.is_empty() { return Err("文件内容为空".into()); }
    if bytes.len() > MAX_FILE_BYTES { return Err("文件过大（超过 24MB），请拆分后再导入".into()); }
    let name = Path::new(file_name).file_name().and_then(|x| x.to_str()).unwrap_or(file_name).to_string();
    let ext = Path::new(&name).extension().and_then(|x| x.to_str()).unwrap_or("").to_lowercase();
    let base_title = Path::new(&name).file_stem().and_then(|x| x.to_str()).unwrap_or("未命名作业").to_string();
    match ext.as_str() {
        "docx" => {
            let text = extract_docx(bytes)?;
            let mut d = parse_plain_with_meta(&text, "docx", "local", &name, &base_title, "");
            // 文件名更具体时保留文件名作标题；正文有实际标题则用正文
            if d["title"].as_str().unwrap_or("").trim().is_empty() || d["title"] == "未命名作业" { d["title"] = json!(base_title); }
            Ok(d)
        }
        "pdf" => {
            let text = extract_pdf(bytes)?;
            let mut d = parse_plain_with_meta(&text, "pdf", "local", &name, &base_title, "");
            if d["title"].as_str().unwrap_or("").trim().is_empty() || d["title"] == "未命名作业" { d["title"] = json!(base_title); }
            Ok(d)
        }
        "html" | "htm" | "xhtml" => {
            let html = String::from_utf8_lossy(bytes).to_string();
            let (plain, qs) = parse_html_document(&html);
            let lines: Vec<String> = plain.lines().map(|l| l.to_string()).collect();
            let detected = detect_title(&lines, &base_title);
            let title = if detected == "未命名作业" { base_title.clone() } else { detected };
            let course = guess_course(&format!("{} {}", base_title, title));
            let due = detect_due_date(&plain);
            Ok(make_draft(title, course, "local", &name, "html", plain.len(), due, qs, Vec::new()))
        }
        "har" => parse_json_bytes(bytes, "local", &name, &base_title),
        "json" => parse_json_bytes(bytes, "local", &name, &base_title),
        "md" | "markdown" | "txt" => {
            let text = String::from_utf8_lossy(bytes).to_string();
            let mut d = parse_plain_with_meta(&text, if ext == "txt" { "txt" } else { "md" }, "local", &name, &base_title, "");
            if d["title"].as_str().unwrap_or("").trim().is_empty() || d["title"] == "未命名作业" { d["title"] = json!(base_title); }
            Ok(d)
        }
        _ => {
            // 未知扩展名：尝试当作文本解析，二进制直接拒绝
            if bytes.iter().take(1024).any(|b| *b == 0) {
                return Err(format!("暂不支持 .{ext} 文件。支持 docx / pdf / md / txt / html / json / har。"));
            }
            let text = String::from_utf8_lossy(bytes).to_string();
            let mut d = parse_plain_with_meta(&text, "txt", "local", &name, &base_title, "");
            if d["title"].as_str().unwrap_or("").trim().is_empty() || d["title"] == "未命名作业" { d["title"] = json!(base_title); }
            Ok(d)
        }
    }
}

pub fn parse_local_path(path: &str) -> Result<Value, String> {
    let p = Path::new(path.trim());
    if !p.is_file() { return Err(format!("文件不存在：{}", path.trim())); }
    let meta = std::fs::metadata(p).map_err(|e| format!("读取文件信息失败: {e}"))?;
    if meta.len() as usize > MAX_FILE_BYTES { return Err("文件过大（超过 32MB），请拆分后再导入".into()); }
    let bytes = std::fs::read(p).map_err(|e| format!("读取文件失败: {e}"))?;
    let name = p.file_name().and_then(|x| x.to_str()).unwrap_or("未命名作业");
    parse_upload(name, &bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_inline_choice_and_blank_answers() {
        let text = "第1次作业\n\n一、单选题（2 题）\n1. 若a是整型变量，表达式 ~(a^~a)等价于 〔c〕 【 正确答案: C】\nA. ~a\nB. 1\nC. 0\nD. 2\n得分：2.00\n2. 以下说法正确的是 【答案：B】。\nA.甲\nB.乙\nC.丙\nD.丁\n\n二、填空题\n1. 下列程序段的输出结果是____ 【答案：k=0#flag=1】。\n";
        let qs = parse_questions_from_text(text);
        assert_eq!(qs.len(), 3, "{qs:?}");
        assert_eq!(qs[0]["type"], "choice");
        assert_eq!(qs[0]["ans"], 2);
        assert_eq!(qs[0]["opts"][2], "0");
        assert!(!qs[0]["stem"].as_str().unwrap().contains("正确答案"));
        assert_eq!(qs[1]["ans"], 1);
        assert_eq!(qs[2]["type"], "blank");
        assert_eq!(qs[2]["ansText"], "k=0#flag=1");
    }

    #[test]
    fn parses_c_style_concatenated_options() {
        let text = "选择题\n1. 能正确表示逻辑关系的C语言表达式是 【答案：D】。A.a>=10 or a<=10B.a>=0 | a<=10C.a>=10 && a<=0D.a>=10 || a<=0\n2. 将以下if-else语句补充完整，正确的选项是 【答案：C】。\nif(x>=y)\n{printf(\"max=%d\\n\",x);}\nA.else;\nB.else{\nC.}else{\nD.else\n";
        let qs = parse_questions_from_text(text);
        assert_eq!(qs.len(), 2, "{qs:?}");
        assert_eq!(qs[0]["ans"], 3);
        assert_eq!(qs[0]["opts"][3], "a>=10 || a<=0");
        assert_eq!(qs[1]["opts"][2], "}else{");
    }

    #[test]
    fn parses_english_markdown_options_and_answers() {
        let text = "# 新视野英语 练习版\n\n### Unit 1 · News report 1\n\n1. What does the news report say?　【题干中译】这篇新闻报道说了什么？\nA. It is held twice a year. 每年两次　B. It dates back to 2,000 years ago. 两千年前　C. It attracts 140 teams. 140支队伍　D. It is a professional race. 专业比赛\n【答案】C. It attracts 140 teams. 140支队伍\n\n2. What do we learn about Kasten Hahn?　【题干中译】关于Kasten Hahn？\nA. He represented a company. 代表公司　B. He was delighted. 很高兴　C. He enjoyed the race. 喜欢比赛　D. He received items. 收到物品\n【答案】B. He was delighted. 很高兴\n\n### Unit 1 · News report 2\n\n1. What is the main feature?　【题干中译】主要特色？\nA. Board games　B. Coffee　C. Books　D. Music\n【答案】A. Board games\n";
        let qs = parse_questions_from_text(text);
        assert_eq!(qs.len(), 3, "{qs:?}");
        assert_eq!(qs[0]["type"], "choice");
        assert_eq!(qs[0]["ans"], 2);
        assert_eq!(qs[0]["opts"].as_array().unwrap().len(), 4);
        assert_eq!(qs[1]["ans"], 1);
        assert_eq!(qs[2]["stem"], "What is the main feature? 【题干中译】主要特色？");
    }

    #[test]
    fn parses_math_docx_style_blocks() {
        let text = "一、课后作业（含答案与解析）\n第 1 题 · 解答题\n题目： 设函数，求极限。\n作答原图：\n我的作答（转写）： 因为所以\n标准答案： 存在，值为1;不存在\n解析： 在去心邻域内极限存在。\n第 2 题 · 计算题\n题目： 求下列函数的极限。\n标准答案： 0\n解析： 夹逼原理。\n";
        let qs = parse_questions_from_text(text);
        assert_eq!(qs.len(), 2, "{qs:?}");
        assert_eq!(qs[0]["type"], "short");
        assert_eq!(qs[0]["stem"], "设函数，求极限。");
        assert_eq!(qs[0]["ansText"], "存在，值为1;不存在");
        assert_eq!(qs[0]["exp"], "在去心邻域内极限存在。");
        assert_eq!(qs[1]["ansText"], "0");
        assert!(!qs[0]["stem"].as_str().unwrap().contains("作答原图"));
    }

    #[test]
    fn parses_c_programming_block() {
        let text = "编程题\n1. 求整数均值\n【问题描述】输入4个整数，计算并输出和与平均值。\n【样例输入】1 2 3 4\n【样例输出】10 2.5\n参考代码（C）\n#include <stdio.h>\nint main(void) { return 0; }\n讲解：四个数累加得到和。\n2. 阶梯电价\n【问题描述】计算电费。\n参考代码（C）\nint main() { return 0; }\n";
        let qs = parse_questions_from_text(text);
        assert_eq!(qs.len(), 2, "{qs:?}");
        assert_eq!(qs[0]["type"], "short");
        assert!(qs[0]["stem"].as_str().unwrap().contains("求整数均值"));
        assert!(qs[0]["ansText"].as_str().unwrap().contains("int main"));
        assert!(qs[0]["exp"].as_str().unwrap().contains("四个数累加"));
        assert!(qs[1]["opts"].as_array().unwrap().is_empty());
    }

    #[test]
    fn parses_json_questions() {
        let v = json!({"data": {"questions": [
            {"id": 1, "stem": "<p>1+1=?</p>", "options": ["1", "2", "3"], "answer": "B", "analysis": "基础运算"},
            {"stem": "地球是圆的。", "type": "判断题", "answer": true}
        ]}});
        let qs = questions_from_json(&v);
        assert_eq!(qs.len(), 2, "{qs:?}");
        assert_eq!(qs[0]["stem"], "1+1=?");
        assert_eq!(qs[0]["ans"], 1);
        assert_eq!(qs[0]["opts"][1], "2");
        assert_eq!(qs[1]["type"], "tf");
        assert_eq!(qs[1]["ans"], true);
    }

    #[test]
    fn parses_html_text_with_inline_type() {
        let html = r#"<html><body><div class="TiMu"><div class="Zy_TItle"><p>1.【单选题】以下属于输出设备的是（ ）</p></div><ul><li>A、键盘</li><li>B、鼠标</li><li>C、显示器</li><li>D、扫描仪</li></ul><div>我的答案：A 正确答案：C</div></div></body></html>"#;
        let (txt, qs) = parse_html_document(html);
        assert!(txt.contains("显示器"));
        assert_eq!(qs.len(), 1, "{qs:?} {txt}");
        assert_eq!(qs[0]["type"], "choice");
        assert_eq!(qs[0]["ans"], 2);
        assert_eq!(qs[0]["opts"][2], "显示器");
    }

    #[test]
    fn extracts_minimal_pdf_text() {
        let content = b"BT /F1 12 Tf 72 720 Td (1. What is 2+2?) Tj 0 -14 Td (A. 3) Tj T* (B. 4) Tj T* (Answer: B) Tj ET";
        let mut pdf: Vec<u8> = b"%PDF-1.4\n1 0 obj\n<< /Length 10 >>\nstream\n".to_vec();
        pdf.extend_from_slice(content);
        pdf.extend_from_slice(b"\nendstream\nendobj\n%%EOF");
        let text = pdf_text(&pdf);
        assert!(text.contains("What is 2+2?"), "{text}");
        let qs = parse_questions_from_text(&text);
        assert_eq!(qs.len(), 1, "{qs:?} text={text}");
        assert_eq!(qs[0]["type"], "choice");
    }

    #[test]
    fn scanned_pdf_reports_helpful_error() {
        let pdf = b"%PDF-1.4\n1 0 obj\n<<>>\nendobj\n%%EOF";
        let err = extract_pdf(pdf).unwrap_err();
        assert!(err.contains("文字层"), "{err}");
    }

    #[test]
    fn detects_course_and_due_date() {
        let text = "第1次作业\n作业时间：2026-10-12 09:50:00 ~ 2026-10-13 22:00:00\n1. 题目内容\nA. 选项一\nB. 选项二\n答案：B\n";
        let d = parse_plain_with_meta(text, "md", "local", "C语言程序设计基础_测试.md", "C语言程序设计基础_测试", "");
        assert_eq!(d["title"], "第1次作业");
        assert_eq!(d["course"], "程序设计基础(C)");
        assert_eq!(d["dueDate"], "2026-10-13 22:00:00");
    }

    #[test]
    fn extracts_docx_paragraphs_and_entities() {
        let mut cursor = Cursor::new(Vec::new());
        {
            let mut zw = zip::ZipWriter::new(&mut cursor);
            let opt = zip::write::SimpleFileOptions::default();
            zw.start_file("word/document.xml", opt).unwrap();
            use std::io::Write;
            zw.write_all(r#"<?xml version="1.0" encoding="UTF-8"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:r><w:t>第1次作业</w:t></w:r></w:p><w:p><w:r><w:t>1. C语言中 1&lt;2 &amp;&amp; 2&lt;3 的结果是 【答案：对】</w:t></w:r></w:p><w:p><w:r><w:t>A. 对</w:t></w:r></w:p><w:p><w:r><w:t>B. 错</w:t></w:r></w:p></w:body></w:document>"#.as_bytes()).unwrap();
            zw.finish().unwrap();
        }
        let bytes = cursor.into_inner();
        let text = extract_docx(&bytes).unwrap();
        assert!(text.contains("第1次作业"));
        assert!(text.contains("1<2 && 2<3"), "{text:?}");
    }
}
