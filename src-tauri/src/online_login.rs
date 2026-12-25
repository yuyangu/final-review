//! 在线学习平台登录：U校园账号密码（AES-128-CBC）、知到扫码（CAS 票据）、
//! 雨课堂 / 学习通 / U校园 Cookie 登录校验。
//! 登录态只保存在本次运行的内存里（Cookie 串返回给前端），不写入磁盘。

use crate::assign_online::{
    collect_chaoxing_courses, collect_yuketang_courses, get_str, parse_json_text, response_message,
    str_of, CourseAcc,
};
use aes::cipher::{generic_array::GenericArray, BlockEncrypt, KeyInit};
use aes::Aes128;
use reqwest::header::HeaderMap;
use reqwest::{Client, Method};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::State;

const UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
const MAX_COOKIE_LEN: usize = 12000;
const MAX_BODY_LEN: usize = 4 * 1024 * 1024;

/* ---------------- Cookie 罐 ---------------- */

#[derive(Clone, Debug)]
struct Cookie {
    name: String,
    value: String,
    domain: String,
    host_only: bool,
    path: String,
    secure: bool,
}

#[derive(Clone, Debug, Default)]
pub struct CookieJar {
    cookies: Vec<Cookie>,
}

fn domain_matches(host: &str, domain: &str) -> bool {
    if host == domain {
        return true;
    }
    host.len() > domain.len()
        && host.ends_with(domain)
        && host.as_bytes()[host.len() - domain.len() - 1] == b'.'
}

fn default_cookie_path(req_path: &str) -> String {
    if !req_path.starts_with('/') {
        return "/".to_string();
    }
    match req_path.rfind('/') {
        Some(0) | None => "/".to_string(),
        Some(i) => req_path[..i].to_string(),
    }
}

fn path_matches(req_path: &str, cookie_path: &str) -> bool {
    if req_path == cookie_path {
        return true;
    }
    if !req_path.starts_with(cookie_path) {
        return false;
    }
    if cookie_path.ends_with('/') {
        return true;
    }
    req_path.as_bytes().get(cookie_path.len()) == Some(&b'/')
}

impl CookieJar {
    fn store(&mut self, request_url: &str, headers: &HeaderMap) {
        let Ok(u) = url::Url::parse(request_url) else { return };
        let req_host = u.host_str().unwrap_or("").to_ascii_lowercase();
        let req_path = u.path().to_string();
        for hv in headers.get_all("set-cookie").iter() {
            let Ok(raw) = hv.to_str() else { continue };
            let mut parts = raw.split(';');
            let Some(first) = parts.next() else { continue };
            let Some((name, value)) = first.trim().split_once('=') else { continue };
            let name = name.trim();
            if name.is_empty() {
                continue;
            }
            let value = value.trim().to_string();
            let mut domain = req_host.clone();
            let mut host_only = true;
            let mut path = default_cookie_path(&req_path);
            let mut secure = false;
            let mut dropped = false;
            for attr in parts {
                let attr = attr.trim();
                if attr.is_empty() {
                    continue;
                }
                let (k, v) = match attr.split_once('=') {
                    Some((k, v)) => (k.trim().to_ascii_lowercase(), v.trim().to_string()),
                    None => (attr.to_ascii_lowercase(), String::new()),
                };
                match k.as_str() {
                    "domain" => {
                        let d = v.trim_start_matches('.').to_ascii_lowercase();
                        if !d.is_empty() {
                            if domain_matches(&req_host, &d) {
                                domain = d;
                                host_only = false;
                            } else {
                                dropped = true;
                            }
                        }
                    }
                    "path" => {
                        if v.starts_with('/') {
                            path = v;
                        }
                    }
                    "secure" => secure = true,
                    "max-age" => {
                        if let Ok(n) = v.parse::<i64>() {
                            if n <= 0 {
                                dropped = true;
                            }
                        }
                    }
                    _ => {}
                }
            }
            let pos = self.cookies.iter().position(|c| c.name == name && c.domain == domain && c.path == path);
            match (pos, dropped) {
                // Max-Age<=0 且已有同名 Cookie：删除
                (Some(i), true) => {
                    self.cookies.remove(i);
                }
                (Some(i), false) => {
                    let existing = &mut self.cookies[i];
                    existing.value = value;
                    existing.host_only = host_only;
                    existing.secure = secure;
                }
                (None, false) => {
                    self.cookies.push(Cookie { name: name.to_string(), value, domain, host_only, path, secure });
                }
                (None, true) => {}
            }
        }
    }

    fn header_for(&self, request_url: &str) -> String {
        let Ok(u) = url::Url::parse(request_url) else { return String::new() };
        let host = u.host_str().unwrap_or("").to_ascii_lowercase();
        let path = u.path();
        let is_https = u.scheme() == "https";
        let mut seen: HashSet<&str> = HashSet::new();
        let mut parts: Vec<String> = Vec::new();
        for c in &self.cookies {
            if c.secure && !is_https {
                continue;
            }
            let host_ok = if c.host_only { host == c.domain } else { domain_matches(&host, &c.domain) };
            if !host_ok || !path_matches(path, &c.path) || !seen.insert(c.name.as_str()) {
                continue;
            }
            parts.push(format!("{}={}", c.name, c.value));
        }
        parts.join("; ")
    }

    /// 汇总整个会话的 Cookie 串（同名只保留最后一次写入的值），交给前端作为登录态。
    pub fn to_header(&self) -> String {
        let mut seen: HashSet<&str> = HashSet::new();
        let mut picked: Vec<&Cookie> = Vec::new();
        for c in self.cookies.iter().rev() {
            if seen.insert(c.name.as_str()) {
                picked.push(c);
            }
        }
        picked.reverse();
        picked.iter().map(|c| format!("{}={}", c.name, c.value)).collect::<Vec<_>>().join("; ")
    }
}

/* ---------------- HTTP 小工具 ---------------- */

struct Resp {
    status: u16,
    location: Option<String>,
    text: String,
}

fn net_err(e: &reqwest::Error) -> String {
    if e.is_timeout() {
        "请求超时，请检查网络或稍后重试".into()
    } else if e.is_connect() {
        "无法连接平台服务器（可能需要校园网或代理）".into()
    } else if e.is_redirect() {
        "重定向次数过多".into()
    } else {
        e.to_string()
    }
}

fn build_client() -> Result<Client, String> {
    Client::builder()
        .timeout(Duration::from_secs(20))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|e| format!("初始化网络客户端失败: {e}"))
}

async fn send_once(
    client: &Client,
    jar: &mut CookieJar,
    method: Method,
    url: &str,
    headers: &[(&str, &str)],
    body: Option<String>,
) -> Result<Resp, String> {
    let mut req = client.request(method, url).header("User-Agent", UA).header("Accept-Language", "zh-CN,zh;q=0.9,en;q=0.6");
    for (k, v) in headers {
        req = req.header(*k, *v);
    }
    let cookie = jar.header_for(url);
    if !cookie.is_empty() {
        req = req.header("Cookie", &cookie);
    }
    if let Some(b) = body {
        req = req.body(b);
    }
    let resp = req.send().await.map_err(|e| format!("网络请求失败：{}", net_err(&e)))?;
    let status = resp.status().as_u16();
    let hdr = resp.headers().clone();
    jar.store(url, &hdr);
    let location = hdr.get("location").and_then(|v| v.to_str().ok()).map(|s| s.to_string());
    let bytes = resp.bytes().await.map_err(|e| format!("读取响应失败：{}", net_err(&e)))?;
    if bytes.len() > MAX_BODY_LEN {
        return Err("平台返回内容过大，已停止读取".into());
    }
    let text = String::from_utf8_lossy(&bytes).to_string();
    Ok(Resp { status, location, text })
}

fn pct_encode(s: &str) -> String {
    url::form_urlencoded::byte_serialize(s.as_bytes()).collect()
}

fn normalize_cookie_input(cookie: &str) -> String {
    let c = cookie.trim();
    let c = c.strip_prefix("Cookie:").or_else(|| c.strip_prefix("cookie:")).unwrap_or(c);
    c.trim().to_string()
}

/* ---------------- U校园：AES-128-CBC 账号密码登录 ---------------- */

const UNIPUS_AES_KEY: &str = "8AD70B641C024C7ADA2ECD082EC0334F";
const UNIPUS_IV: [u8; 16] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16];

/// 与 U校园 门户 usso.min.js 中 Pf() 完全一致：
/// AES-128-CBC / PKCS#7，密钥为十六进制串 8AD70B64…334F，IV 为 0x01..0x10，输出大写十六进制。
pub fn unipus_encrypt(plain: &str) -> String {
    let key = hex::decode(UNIPUS_AES_KEY).expect("static key");
    let cipher = Aes128::new(GenericArray::from_slice(&key));
    let mut buf = plain.as_bytes().to_vec();
    let pad = 16 - (buf.len() % 16);
    buf.extend(std::iter::repeat(pad as u8).take(pad));
    let mut prev = UNIPUS_IV;
    let mut out = Vec::with_capacity(buf.len());
    for chunk in buf.chunks(16) {
        let mut block = [0u8; 16];
        for i in 0..16 {
            block[i] = chunk[i] ^ prev[i];
        }
        let mut g = GenericArray::clone_from_slice(&block);
        cipher.encrypt_block(&mut g);
        prev.copy_from_slice(&g);
        out.extend_from_slice(&g);
    }
    hex::encode_upper(out)
}

fn unipus_login_error(code: &str, msg: &str) -> String {
    let m = match code {
        "1506" => "账号需要完成安全验证（图形/滑块验证码），暂不支持自动验证；请改用浏览器登录后粘贴 Cookie。",
        "1507" => "今日登录尝试次数过多，请稍后再试，或改用浏览器登录后粘贴 Cookie。",
        "1502" | "1504" | "1505" | "1509" => "账号需要短信/图形验证码校验，暂不支持自动验证；请改用浏览器登录后粘贴 Cookie。",
        "2011" | "2016" => "登录票据无效或为空，请重试。",
        "5005" => "该账号尚未绑定 U校园 服务，请先在网页端完成绑定。",
        "7026" => "该账号尚未完成授权，请先在 U校园 网页端同意授权。",
        "3307" => "该账号不在当前服务的白名单内。",
        _ => "",
    };
    if !m.is_empty() {
        return m.to_string();
    }
    if msg.trim().is_empty() {
        format!("U校园 登录失败（错误码 {code}）")
    } else {
        format!("U校园 登录失败：{}（错误码 {code}）", msg.trim())
    }
}

fn unipus_profile(user_info: &Value) -> Value {
    json!({
        "name": get_str(user_info, &["name", "nickname"]),
        "studentId": get_str(user_info, &["code", "studentCode"]),
        "school": get_str(user_info, &["schName", "schoolName"]),
        "userId": get_str(user_info, &["ssoId", "appUserId"]),
    })
}

/// 解析 `/api/cmgt/course/my/bookshelf` 的响应：优先返回班级课程（含课程名与班级名），
/// 其余（个人课程等）按教材名返回。
pub fn parse_unipus_courses(v: &Value) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let Some(groups) = v.pointer("/value/groups").and_then(|g| g.as_object()) else { return out };
    for key in ["CLASS_COURSE", "PERSONAL"] {
        let Some(arr) = groups.get(key).and_then(|x| x.as_array()) else { continue };
        for item in arr {
            let book = get_str(item, &["name", "courseName"]);
            let resource = get_str(item, &["resourceId"]);
            let instance = get_str(item, &["instanceId"]);
            let classes = item.get("classCourses").and_then(|x| x.as_array()).cloned().unwrap_or_default();
            if classes.is_empty() {
                let id = if resource.is_empty() { instance.clone() } else { resource.clone() };
                if !id.is_empty() && !book.is_empty() && seen.insert(id.clone()) {
                    out.push(json!({"id": id, "name": book, "textbook": book, "className": ""}));
                }
                continue;
            }
            for c in classes {
                let course_id = get_str(&c, &["courseId", "course_id", "id"]);
                let course_name = get_str(&c, &["courseName", "course_name", "name"]);
                let id = if !course_id.is_empty() { course_id.clone() } else if !instance.is_empty() { instance.clone() } else { resource.clone() };
                let name = if !course_name.is_empty() { course_name } else { book.clone() };
                if id.is_empty() || name.is_empty() || !seen.insert(id.clone()) {
                    continue;
                }
                let textbook = if book.is_empty() || book == name { String::new() } else { book.clone() };
                out.push(json!({
                    "id": id,
                    "name": name,
                    "textbook": textbook,
                    "className": get_str(&c, &["className", "class_name"]),
                }));
            }
        }
    }
    out
}

fn api_code_ok(v: &Value) -> bool {
    matches!(str_of(v.get("code")).as_str(), "1" | "200" | "0" | "success" | "SUCCESS")
}

async fn unipus_fetch_apis(client: &Client, jar: &mut CookieJar) -> Result<(Value, Vec<Value>), String> {
    let headers = [
        ("Accept", "application/json, text/plain, */*"),
        ("Referer", "https://uai.unipus.cn/portal"),
        ("Origin", "https://uai.unipus.cn"),
    ];
    let r = send_once(client, jar, Method::GET, "https://uai.unipus.cn/api/account/user/info", &headers, None).await?;
    let v: Value = serde_json::from_str(r.text.trim()).map_err(|_| format!("读取 U校园 用户信息失败（HTTP {}）", r.status))?;
    if !api_code_ok(&v) || v.pointer("/value/userInfo").is_none() {
        return Err(format!("读取 U校园 用户信息失败：{}", response_message(&v, &r.text)));
    }
    let profile = unipus_profile(v.pointer("/value/userInfo").unwrap_or(&Value::Null));

    let r = send_once(client, jar, Method::GET, "https://uai.unipus.cn/api/cmgt/course/my/bookshelf", &headers, None).await?;
    let courses = match serde_json::from_str::<Value>(r.text.trim()) {
        Ok(v) if api_code_ok(&v) => parse_unipus_courses(&v),
        _ => Vec::new(),
    };
    Ok((profile, courses))
}

async fn login_unipus(username: &str, password: &str) -> Result<Value, String> {
    let username = username.trim();
    if username.is_empty() {
        return Err("请填写 U校园 账号（手机号 / 学号 / 邮箱）".into());
    }
    if password.is_empty() {
        return Err("请填写 U校园 密码".into());
    }
    if username.chars().count() > 128 || password.chars().count() > 256 {
        return Err("账号或密码过长".into());
    }
    let client = build_client()?;
    let mut jar = CookieJar::default();
    // 先访问门户，拿到访客 Cookie（与浏览器登录前的行为一致）
    let _ = send_once(
        &client,
        &mut jar,
        Method::GET,
        "https://uai.unipus.cn/portal",
        &[("Accept", "text/html,application/xhtml+xml,*/*")],
        None,
    )
    .await;

    let body = json!({
        "service": "https://uai.unipus.cn",
        "username": unipus_encrypt(username),
        "password": unipus_encrypt(password),
        "remember": true,
        "agreement": true,
    })
    .to_string();
    let r = send_once(
        &client,
        &mut jar,
        Method::POST,
        "https://sso.unipus.cn/sso/0.1/sso/cip/login",
        &[
            ("Content-Type", "application/json"),
            ("Accept", "application/json, text/plain, */*"),
            ("Origin", "https://uai.unipus.cn"),
            ("Referer", "https://uai.unipus.cn/"),
        ],
        Some(body),
    )
    .await?;
    let v = parse_json_resp(&r, "U校园 登录接口")?;
    let code = str_of(v.get("code"));
    if code != "0" {
        return Err(unipus_login_error(&code, &get_str(&v, &["msg", "message"])));
    }
    let rs = v.get("rs").cloned().unwrap_or(Value::Null);
    let service_ticket = get_str(&rs, &["serviceTicket"]);
    if service_ticket.is_empty() {
        return Err("U校园 登录成功但未返回服务票据，请稍后重试".into());
    }

    // 校验 serviceTicket 换取业务 jwt
    let validate_url = format!(
        "https://sso.unipus.cn/sso/serviceTicket/validate?service=https:%2F%2Fuai.unipus.cn&ticket={}",
        pct_encode(&service_ticket)
    );
    let r = send_once(
        &client,
        &mut jar,
        Method::GET,
        &validate_url,
        &[("Accept", "application/json, text/plain, */*"), ("Referer", "https://uai.unipus.cn/")],
        None,
    )
    .await?;
    let vv = parse_json_resp(&r, "U校园 票据校验")?;
    if str_of(vv.get("code")) != "0" {
        return Err(format!("U校园 票据校验失败：{}", get_str(&vv, &["msg", "message"])));
    }

    // 用票据进入门户（换取门户域 Cookie）
    let portal_url = format!("https://uai.unipus.cn/portal?ticket={}&service=https://uai.unipus.cn", pct_encode(&service_ticket));
    let _ = send_once(
        &client,
        &mut jar,
        Method::GET,
        &portal_url,
        &[("Accept", "text/html,application/xhtml+xml,*/*"), ("Referer", "https://uai.unipus.cn/portal/sso/login")],
        None,
    )
    .await;

    let (profile, courses) = unipus_fetch_apis(&client, &mut jar).await?;
    let cookie = jar.to_header();
    if cookie.is_empty() {
        return Err("U校园 登录后未获得会话 Cookie，请稍后重试".into());
    }
    if cookie.len() > MAX_COOKIE_LEN {
        return Err("登录后的 Cookie 过长，无法在本次会话中保存".into());
    }
    Ok(json!({
        "ok": true,
        "platform": "unipus",
        "profile": profile,
        "courses": courses,
        "cookie": cookie,
    }))
}

fn parse_json_resp(r: &Resp, what: &str) -> Result<Value, String> {
    if !(200..300).contains(&r.status) {
        return Err(format!("{what}返回 HTTP {}", r.status));
    }
    serde_json::from_str(r.text.trim()).map_err(|_| format!("{what}返回的不是 JSON，可能被网关拦截或接口已变更"))
}

/* ---------------- 知到：扫码登录 + CAS ---------------- */

const ZHS_QR_IMG: &str = "https://user.zhihuishu.com/zhsuser/qrCodeLogin/getLoginQrImg";
const ZHS_QR_INFO: &str = "https://user.zhihuishu.com/zhsuser/qrCodeLogin/getLoginQrInfo";

pub struct QrSession {
    pub platform: String,
    pub jar: CookieJar,
    pub created: Instant,
}

#[derive(Default)]
pub struct OnlineLoginState {
    qr: Mutex<HashMap<String, QrSession>>,
}

impl OnlineLoginState {
    fn lock_qr(&self) -> Result<std::sync::MutexGuard<'_, HashMap<String, QrSession>>, String> {
        self.qr.lock().map_err(|_| "登录状态暂时不可用，请重试".to_string())
    }
}

fn zhs_profile(cert: &Value) -> Value {
    let list = cert.get("certifyList").and_then(|x| x.as_array()).cloned().unwrap_or_default();
    let chosen = list
        .iter()
        .find(|x| get_str(x, &["isDeleted"]).to_lowercase() != "true" && get_str(x, &["status"]) == "1")
        .or_else(|| list.first())
        .cloned()
        .unwrap_or(Value::Null);
    json!({
        "name": get_str(cert, &["realName", "name"]),
        "userId": get_str(cert, &["userId"]),
        "studentId": get_str(&chosen, &["code"]),
        "school": get_str(&chosen, &["schoolName"]),
        "college": get_str(&chosen, &["collegeName"]),
        "major": get_str(&chosen, &["majorName"]),
    })
}

fn zhs_redirect_allowed(host: &str) -> bool {
    domain_matches(host, "zhihuishu.com") || domain_matches(host, "polymas.com")
}

async fn follow_get(client: &Client, jar: &mut CookieJar, start_url: &str, headers: &[(&str, &str)], max_hops: usize) -> Result<(String, Resp), String> {
    let mut url = start_url.to_string();
    for _ in 0..max_hops {
        let r = send_once(client, jar, Method::GET, &url, headers, None).await?;
        let Some(loc) = r.location.clone() else { return Ok((url, r)) };
        if !(300..400).contains(&r.status) {
            return Ok((url, r));
        }
        let next = url::Url::parse(&url)
            .and_then(|b| b.join(&loc))
            .map_err(|_| "登录跳转地址无效".to_string())?;
        let host = next.host_str().unwrap_or("").to_ascii_lowercase();
        if !zhs_redirect_allowed(&host) {
            return Err("登录跳转到了非知到域名，已停止".into());
        }
        if next.scheme() != "https" {
            return Err("登录跳转使用了不安全协议，已停止".into());
        }
        url = next.to_string();
    }
    Err("登录跳转次数过多，已停止".into())
}

async fn zhs_cas_login(client: &Client, jar: &mut CookieJar, once_password: &str) -> Result<String, String> {
    let gologin = "https://onlineservice-api.zhihuishu.com/gateway/f/v1/login/gologin";
    let sso = format!("https://cloudapi.polymas.com/oauth/login/ssoLogin?redirect={}", pct_encode(gologin));
    let service = pct_encode(&sso);
    let start = format!("https://passport.zhihuishu.com/login?pwd={}&service={}", pct_encode(once_password), service);
    let headers = [
        ("Accept", "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8"),
        ("Referer", "https://login.zhihuishu.com/"),
    ];
    let (final_url, resp) = follow_get(client, jar, &start, &headers, 12).await?;
    let host = url::Url::parse(&final_url).ok().and_then(|u| u.host_str().map(|s| s.to_ascii_lowercase())).unwrap_or_default();
    let reached = !host.is_empty()
        && host != "passport.zhihuishu.com"
        && host != "cloudapi.polymas.com"
        && !host.starts_with("onlineservice-api")
        && resp.status < 400
        && zhs_redirect_allowed(&host);
    if !reached {
        return Err("知到登录票据校验未通过（可能已过期），请重新扫码".into());
    }
    let has_session = jar.cookies.iter().any(|c| matches!(c.name.as_str(), "SESSION" | "CASTGC") && !c.value.is_empty());
    if !has_session {
        return Err("知到登录未建立有效会话，请重新扫码".into());
    }
    let cookie = jar.to_header();
    if cookie.len() > MAX_COOKIE_LEN {
        return Err("登录后的 Cookie 过长，无法在本次会话中保存".into());
    }
    Ok(cookie)
}

async fn qrcode_start_impl(platform: &str) -> Result<(Value, QrSession), String> {
    if platform.trim() != "zhihuishu" {
        return Err("该平台暂不支持扫码登录".into());
    }
    let client = build_client()?;
    let mut jar = CookieJar::default();
    let r = send_once(
        &client,
        &mut jar,
        Method::GET,
        ZHS_QR_IMG,
        &[("Accept", "*/*"), ("Referer", "https://login.zhihuishu.com/"), ("Origin", "https://login.zhihuishu.com")],
        None,
    )
    .await?;
    if !(200..300).contains(&r.status) {
        return Err(format!("获取知到登录二维码失败（HTTP {}）", r.status));
    }
    let v = parse_json_resp(&r, "知到二维码接口")?;
    let img = get_str(&v, &["img"]);
    let token = get_str(&v, &["qrToken"]);
    if img.is_empty() || token.is_empty() {
        return Err(format!("知到没有返回二维码：{}", response_message(&v, &r.text)));
    }
    let image = if img.starts_with("data:") || img.starts_with("https://") {
        img
    } else {
        format!("data:image/png;base64,{img}")
    };
    let out = json!({
        "ok": true,
        "platform": "zhihuishu",
        "token": token,
        "image": image,
        "expiresInSeconds": 180,
    });
    Ok((out, QrSession { platform: "zhihuishu".to_string(), jar, created: Instant::now() }))
}

async fn qrcode_poll_impl(platform: &str, token: &str, jar: CookieJar) -> (Result<Value, String>, bool) {
    // 返回值第二项表示该二维码会话是否已终止（成功 / 过期），调用方据此清理内存。
    if platform.trim() != "zhihuishu" {
        return (Err("该平台暂不支持扫码登录".into()), true);
    }
    let token = token.trim();
    if token.is_empty() || token.len() > 128 || !token.chars().all(|c| c.is_ascii_alphanumeric()) {
        return (Err("二维码令牌无效，请重新获取".into()), true);
    }
    let client = match build_client() {
        Ok(c) => c,
        Err(e) => return (Err(e), false),
    };
    let mut jar = jar;
    let url = format!("{ZHS_QR_INFO}?qrToken={token}");
    let r = match send_once(
        &client,
        &mut jar,
        Method::GET,
        &url,
        &[("Accept", "*/*"), ("Referer", "https://login.zhihuishu.com/"), ("Origin", "https://login.zhihuishu.com")],
        None,
    )
    .await
    {
        Ok(r) => r,
        Err(e) => return (Err(e), false),
    };
    if !(200..300).contains(&r.status) {
        return (Err(format!("查询扫码状态失败（HTTP {}）", r.status)), false);
    }
    let v = match parse_json_resp(&r, "知到扫码状态") {
        Ok(v) => v,
        Err(e) => return (Err(e), false),
    };
    let status = v.get("status").and_then(|x| x.as_i64()).unwrap_or(-1);
    match status {
        1 => {
            let once = get_str(&v, &["oncePassword"]);
            if once.is_empty() {
                return (Err("知到提示登录成功但未返回票据，请重新获取二维码".into()), true);
            }
            match zhs_cas_login(&client, &mut jar, &once).await {
                Ok(cookie) => {
                    let profile = zhs_profile(v.get("certifyInfo").unwrap_or(&Value::Null));
                    (
                        Ok(json!({
                            "ok": true,
                            "status": "confirmed",
                            "platform": "zhihuishu",
                            "profile": profile,
                            "courses": [],
                            "cookie": cookie,
                            "message": "知到登录成功",
                        })),
                        true,
                    )
                }
                Err(e) => (Err(e), true),
            }
        }
        2 => (
            Ok(json!({"ok": true, "status": "expired", "message": "二维码已过期，请重新获取"})),
            true,
        ),
        0 => (
            Ok(json!({"ok": true, "status": "scanned", "message": "已扫码，请在手机上确认登录"})),
            false,
        ),
        -1 => (
            Ok(json!({"ok": true, "status": "waiting", "message": "等待扫码"})),
            false,
        ),
        _ => {
            let msg = get_str(&v, &["msg", "message"]);
            (
                Ok(json!({"ok": true, "status": "waiting", "message": if msg.is_empty() { "等待扫码".to_string() } else { msg }})),
                false,
            )
        }
    }
}

/* ---------------- Cookie 登录校验（雨课堂 / 学习通 / U校园） ---------------- */

async fn yuketang_login(cookie: &str, host: &str) -> Result<Value, String> {
    let h = host.trim().trim_start_matches("https://").trim_start_matches("http://").trim_end_matches('/').split('/').next().unwrap_or("");
    let hostname = if h.is_empty() { "www.yuketang.cn".to_string() } else { h.to_ascii_lowercase() };
    if !(hostname == "yuketang.cn" || hostname.ends_with(".yuketang.cn")) {
        return Err(format!("服务器域名不在平台允许范围内：{hostname}"));
    }
    let base = format!("https://{hostname}");
    let client = build_client()?;
    let referer = format!("{base}/web");
    let headers = [
        ("Accept", "application/json, text/plain, */*"),
        ("xtbz", "ykt"),
        ("Referer", referer.as_str()),
        ("Origin", base.as_str()),
    ];
    let url = format!("{base}/v2/api/web/courses/list?identity=2");
    let r = send_cookie_get(&client, &url, cookie, &headers).await?;
    if !(200..300).contains(&r.status) {
        return Err(format!("雨课堂课程列表返回 HTTP {}，Cookie 可能已失效", r.status));
    }
    let v = parse_json_resp(&r, "雨课堂课程列表")?;
    let code = str_of(v.get("code"));
    if !code.is_empty() && code != "0" {
        return Err(format!("雨课堂接口提示：{}", response_message(&v, &r.text)));
    }
    let mut acc = CourseAcc::default();
    collect_yuketang_courses(&v, &mut acc, 0);
    let courses = acc.courses;

    let profile = match send_cookie_get(&client, &format!("{base}/v2/api/web/userinfo"), cookie, &headers).await {
        Ok(r) => match parse_json_text(&r.text) {
            Some(u) => {
                let first = u.pointer("/data/0").cloned().unwrap_or(Value::Null);
                let name = get_str(&first, &["name"]);
                if name.is_empty() {
                    json!({"name": "雨课堂用户"})
                } else {
                    json!({"name": name, "studentId": get_str(&first, &["school_number"]), "userId": get_str(&first, &["user_id"])})
                }
            }
            None => json!({"name": "雨课堂用户"}),
        },
        Err(_) => json!({"name": "雨课堂用户"}),
    };
    Ok(json!({"ok": true, "platform": "yuketang", "profile": profile, "courses": courses, "cookie": cookie}))
}

async fn send_cookie_get(client: &Client, url: &str, cookie: &str, headers: &[(&str, &str)]) -> Result<Resp, String> {
    let mut jar = CookieJar::default();
    let mut req = client.request(Method::GET, url).header("User-Agent", UA).header("Accept-Language", "zh-CN,zh;q=0.9,en;q=0.6");
    for (k, v) in headers {
        req = req.header(*k, *v);
    }
    if !cookie.is_empty() {
        req = req.header("Cookie", cookie);
    }
    let resp = req.send().await.map_err(|e| format!("网络请求失败：{}", net_err(&e)))?;
    let status = resp.status().as_u16();
    let hdr = resp.headers().clone();
    jar.store(url, &hdr);
    let bytes = resp.bytes().await.map_err(|e| format!("读取响应失败：{}", net_err(&e)))?;
    if bytes.len() > MAX_BODY_LEN {
        return Err("平台返回内容过大，已停止读取".into());
    }
    Ok(Resp { status, location: None, text: String::from_utf8_lossy(&bytes).to_string() })
}

async fn chaoxing_login(cookie: &str) -> Result<Value, String> {
    let client = build_client()?;
    let headers = [
        ("Accept", "application/json, text/plain, */*"),
        ("Referer", "https://mooc1.chaoxing.com/"),
        ("X-Requested-With", "XMLHttpRequest"),
    ];
    let url = "https://mooc1-api.chaoxing.com/mycourse/backclazzdata?view=json&rss=1";
    let r = send_cookie_get(&client, url, cookie, &headers).await?;
    if !(200..300).contains(&r.status) {
        return Err(format!("学习通课程列表返回 HTTP {}，Cookie 可能已失效", r.status));
    }
    let v = parse_json_resp(&r, "学习通课程列表")?;
    if v.get("channelList").is_none() {
        return Err(format!("学习通 Cookie 可能已失效：{}", response_message(&v, &r.text)));
    }
    let mut acc = CourseAcc::default();
    collect_chaoxing_courses(&v, &mut acc);
    let courses = acc.courses;

    let profile = match send_cookie_get(&client, "https://sso.chaoxing.com/apis/login/userLogin4Uname.do", cookie, &[("Accept", "application/json, text/plain, */*")]).await {
        Ok(r) => match parse_json_text(&r.text) {
            Some(u) => {
                let m = u.get("msg").cloned().unwrap_or(Value::Null);
                let name = get_str(&m, &["name", "uname", "nick"]);
                if name.is_empty() {
                    json!({"name": "学习通用户"})
                } else {
                    json!({"name": name, "studentId": get_str(&m, &["studentcode"]), "school": get_str(&m, &["schoolname"]), "userId": get_str(&m, &["uid"])})
                }
            }
            None => json!({"name": "学习通用户"}),
        },
        Err(_) => json!({"name": "学习通用户"}),
    };
    Ok(json!({"ok": true, "platform": "chaoxing", "profile": profile, "courses": courses, "cookie": cookie}))
}

async fn unipus_cookie_login(cookie: &str) -> Result<Value, String> {
    let client = build_client()?;
    let headers = [
        ("Accept", "application/json, text/plain, */*"),
        ("Referer", "https://uai.unipus.cn/portal"),
        ("Origin", "https://uai.unipus.cn"),
    ];
    let r = send_cookie_get(&client, "https://uai.unipus.cn/api/account/user/info", cookie, &headers).await?;
    if !(200..300).contains(&r.status) {
        return Err(format!("读取 U校园 用户信息失败（HTTP {}），Cookie 可能已失效", r.status));
    }
    let v = parse_json_resp(&r, "U校园 用户信息")?;
    if !api_code_ok(&v) || v.pointer("/value/userInfo").is_none() {
        return Err(format!("U校园 Cookie 可能已失效：{}", response_message(&v, &r.text)));
    }
    let profile = unipus_profile(v.pointer("/value/userInfo").unwrap_or(&Value::Null));
    let r = send_cookie_get(&client, "https://uai.unipus.cn/api/cmgt/course/my/bookshelf", cookie, &headers).await?;
    let courses = match serde_json::from_str::<Value>(r.text.trim()) {
        Ok(v) if api_code_ok(&v) => parse_unipus_courses(&v),
        _ => Vec::new(),
    };
    Ok(json!({"ok": true, "platform": "unipus", "profile": profile, "courses": courses, "cookie": cookie}))
}

async fn cookie_login_impl(platform: &str, cookie: &str, host: &str) -> Result<Value, String> {
    let p = platform.trim();
    let c = normalize_cookie_input(cookie);
    if c.is_empty() {
        return Err("请先粘贴已登录网页的 Cookie 请求头".into());
    }
    if c.len() > MAX_COOKIE_LEN {
        return Err("Cookie 过长，请只粘贴 Cookie 请求头的值".into());
    }
    if c.contains('\n') || c.contains('\r') {
        return Err("Cookie 不能包含换行符".into());
    }
    match p {
        "yuketang" => yuketang_login(&c, host).await,
        "chaoxing" => chaoxing_login(&c).await,
        "unipus" => unipus_cookie_login(&c).await,
        "zhihuishu" => Err("知到暂不支持直接粘贴 Cookie 登录，请使用扫码登录。".into()),
        _ => Err("该平台暂不支持在线登录".into()),
    }
}

/* ---------------- Tauri 命令 ---------------- */

#[tauri::command(rename_all = "snake_case")]
pub async fn online_login_password(platform: String, username: String, password: String) -> Result<Value, String> {
    match platform.trim() {
        "unipus" => login_unipus(&username, &password).await,
        "zhihuishu" => Err("知到使用知到 App 扫码登录，不需要输入密码。".into()),
        _ => Err("该平台请使用 Cookie 或扫码登录。".into()),
    }
}

#[tauri::command(rename_all = "snake_case")]
pub async fn online_qrcode_start(platform: String, state: State<'_, OnlineLoginState>) -> Result<Value, String> {
    let (out, session) = qrcode_start_impl(&platform).await?;
    let token = get_str(&out, &["token"]);
    let mut map = state.lock_qr()?;
    // 清理超过 15 分钟的旧二维码会话
    map.retain(|_, s| s.created.elapsed() < Duration::from_secs(900));
    map.insert(token, session);
    Ok(out)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn online_qrcode_poll(platform: String, token: String, state: State<'_, OnlineLoginState>) -> Result<Value, String> {
    let token = token.trim().to_string();
    if token.is_empty() || token.len() > 128 {
        return Err("二维码令牌无效，请重新获取".into());
    }
    if platform.trim() != "zhihuishu" {
        return Err("该平台暂不支持扫码登录".into());
    }
    let (jar, created) = {
        let map = state.lock_qr()?;
        match map.get(&token) {
            Some(s) if s.platform == platform.trim() => (s.jar.clone(), s.created),
            _ => return Err("二维码会话已失效，请重新获取".into()),
        }
    };
    let stale = created.elapsed() > Duration::from_secs(600);
    let (result, terminal_stale) = if stale {
        (Err("二维码已过期，请重新获取".to_string()), true)
    } else {
        qrcode_poll_impl(&platform, &token, jar).await
    };
    if terminal_stale {
        state.lock_qr()?.remove(&token);
    }
    result
}

#[tauri::command(rename_all = "snake_case")]
pub async fn online_login_cookie(platform: String, cookie: String, host: String) -> Result<Value, String> {
    cookie_login_impl(&platform, &cookie, &host).await
}

/* ---------------- 单元测试 ---------------- */

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unipus_encrypt_matches_js_vectors() {
        // 向量由 Node.js crypto（aes-128-cbc + PKCS#7）独立生成，与门户 usso.min.js 的 Pf() 同参
        assert_eq!(unipus_encrypt("Test1234!"), "F3905102AEF17B6C86B576942E79B6D1");
        assert_eq!(unipus_encrypt("202612303026"), "A5CC3F75B65F1D0B6845A2B8D31535C7");
        assert_eq!(unipus_encrypt("a"), "347117467E30D68BC4B0BB8FE4FD070E");
        // 空串同样走 PKCS#7 整块填充
        assert_eq!(unipus_encrypt("").len(), 32);
        // 输出只含大写十六进制
        assert!(unipus_encrypt("中文密码&符号").chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_lowercase()));
    }

    #[test]
    fn cookie_jar_matches_domains_and_paths() {
        let mut jar = CookieJar::default();
        let mut h = HeaderMap::new();
        h.append("set-cookie", "jwt=abc; Domain=.unipus.cn; Path=/; HttpOnly".parse().unwrap());
        h.append("set-cookie", "Y1v=c2VjcmV0; Domain=unipus.cn; Path=/; Secure".parse().unwrap());
        h.append("set-cookie", "GLOBAL=hostonly; Path=/zhsuser".parse().unwrap());
        h.append("set-cookie", "EVIL=1; Domain=evil.com".parse().unwrap());
        jar.store("https://sso.unipus.cn/sso/serviceTicket/validate", &h);
        assert_eq!(jar.header_for("https://uai.unipus.cn/api/account/user/info"), "jwt=abc; Y1v=c2VjcmV0");
        assert_eq!(jar.header_for("https://unipus.cn/"), "jwt=abc; Y1v=c2VjcmV0");
        assert!(!jar.header_for("https://notunipus.cn/").contains("jwt="));
        assert!(!jar.header_for("https://evil-unipus.cn/").contains("jwt="));
        // 仅 https 发送 secure cookie
        let mut jar2 = CookieJar::default();
        let mut h2 = HeaderMap::new();
        h2.append("set-cookie", "S=1; Path=/; Secure".parse().unwrap());
        jar2.store("https://user.zhihuishu.com/zhsuser/qrCodeLogin/getLoginQrInfo", &h2);
        assert_eq!(jar2.header_for("https://user.zhihuishu.com/zhsuser/qrCodeLogin/getLoginQrInfo?qrToken=1"), "S=1");
        assert_eq!(jar2.header_for("http://user.zhihuishu.com/zhsuser/qrCodeLogin/getLoginQrInfo"), "");
        // 路径限定
        assert!(jar.header_for("https://sso.unipus.cn/zhsuser/qrCodeLogin/getLoginQrImg").contains("GLOBAL=hostonly"));
        assert!(!jar.header_for("https://sso.unipus.cn/other").contains("GLOBAL=hostonly"));
        // to_header 汇总且同名去重
        let all = jar.to_header();
        assert_eq!(all.matches("jwt=").count(), 1);
        assert!(!all.contains("EVIL"));
    }

    #[test]
    fn parses_unipus_profile_and_courses() {
        let bookshelf = json!({"code": 1, "msg": "SUCCESS", "value": {"groups": {
            "CLASS_COURSE": [{
                "resourceId": "course-v2:Unipus+nhce_v4_rw_1+20230116",
                "instanceId": "course-v2:753ba3613002d03+nhce_v4_rw_1+20230116",
                "name": "新视野大学英语（第四版）读写教程1",
                "classCourses": [{"courseId": 388206, "courseName": "新视野大学英语第四版第一册", "classId": "1845314050052423724", "className": "26级计信b5班"}]
            }, {
                "resourceId": "course-v2:noClass",
                "name": "无班级教材",
                "classCourses": []
            }],
            "PERSONAL": [], "EXPIRED": []
        }}});
        let courses = parse_unipus_courses(&bookshelf);
        assert_eq!(courses.len(), 2);
        assert_eq!(courses[0]["id"], "388206");
        assert_eq!(courses[0]["name"], "新视野大学英语第四版第一册");
        assert_eq!(courses[0]["textbook"], "新视野大学英语（第四版）读写教程1");
        assert_eq!(courses[0]["className"], "26级计信b5班");
        assert_eq!(courses[1]["id"], "course-v2:noClass");
        assert_eq!(courses[1]["name"], "无班级教材");
        assert_eq!(courses[1]["className"], "");

        let info = json!({"value": {"userInfo": {"ssoId": "sso-1", "name": "同学甲", "code": "2026001", "phone": "13800000000", "schName": "示例大学"}}});
        let p = unipus_profile(info.pointer("/value/userInfo").unwrap());
        assert_eq!(p["name"], "同学甲");
        assert_eq!(p["studentId"], "2026001");
        assert_eq!(p["school"], "示例大学");
        assert!(!p.to_string().contains("13800000000"), "手机号不应进入登录摘要");
    }

    #[test]
    fn parses_zhihuishu_profile_without_contact() {
        let cert = json!({
            "userId": 123, "realName": "同学乙", "mobile": "138****0000", "avatar": "https://x/a.png",
            "certifyList": [
                {"code": "2026002", "schoolName": "示例大学", "collegeName": "计算机学院", "majorName": "软件工程", "status": 1, "isDeleted": false},
                {"code": "old", "schoolName": "旧学校", "status": 0, "isDeleted": false}
            ]
        });
        let p = zhs_profile(&cert);
        assert_eq!(p["name"], "同学乙");
        assert_eq!(p["studentId"], "2026002");
        assert_eq!(p["school"], "示例大学");
        assert_eq!(p["college"], "计算机学院");
        assert_eq!(p["major"], "软件工程");
        let s = p.to_string();
        assert!(!s.contains("138****0000") && !s.contains("avatar") && !s.contains("旧学校"));
    }

    #[test]
    fn parses_zhihuishu_userinfo_variants() {
        let waiting = json!({"status": -1});
        assert_eq!(waiting["status"], -1);
        let scanned = json!({"status": 0, "msg": "扫描成功"});
        assert_eq!(scanned["status"], 0);
        assert_eq!(get_str(&json!({"status": 1, "oncePassword": "abc"}), &["oncePassword"]), "abc");
    }

    #[test]
    fn redirect_allowlist_only_zhihuishu_and_polymas() {
        assert!(zhs_redirect_allowed("passport.zhihuishu.com"));
        assert!(zhs_redirect_allowed("onlineweb.zhihuishu.com"));
        assert!(zhs_redirect_allowed("cloudapi.polymas.com"));
        assert!(zhs_redirect_allowed("zhihuishu.com"));
        assert!(!zhs_redirect_allowed("zhihuishu.com.evil.com"));
        assert!(!zhs_redirect_allowed("evilzhihuishu.com"));
        assert!(!zhs_redirect_allowed("polymas.com.cn"));
        assert!(!zhs_redirect_allowed(""));
        assert!(!zhs_redirect_allowed("127.0.0.1"));
    }

    #[test]
    fn maps_unipus_login_errors() {
        assert!(unipus_login_error("1506", "").contains("安全验证"));
        assert!(unipus_login_error("1507", "").contains("次数过多"));
        assert!(unipus_login_error("9", "用户名或密码错误").contains("用户名或密码错误"));
        assert!(unipus_login_error("9", "").contains("错误码 9"));
        assert!(!unipus_login_error("2", "密码错误").contains("密码="));
    }

    #[test]
    fn cookie_input_normalization() {
        assert_eq!(normalize_cookie_input(" Cookie: a=1; b=2 "), "a=1; b=2");
        assert_eq!(normalize_cookie_input("cookie:a=1"), "a=1");
        assert_eq!(normalize_cookie_input("   "), "");
    }
}
