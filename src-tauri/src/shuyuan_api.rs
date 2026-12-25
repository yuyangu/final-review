//! 数苑校园接口层：网络请求、登录加密、HAR 解析与 HTML 题干转换。
//!
//! 由 `shuyuan.rs` 作为内部模块引入；不启动任何 HTTP 服务。

use std::collections::HashMap;
use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use base64::Engine;
use rsa::pkcs8::DecodePublicKey;
use rsa::traits::PublicKeyParts;
use rsa::{Pkcs1v15Encrypt, RsaPublicKey};
use serde_json::{Map, Value};

pub const DEFAULT_BASE: &str = "http://gxnu.gx.math168.com/campusapp";
pub const DEFAULT_UA: &str = "SciyardApp--HttpRequest";
pub const DEFAULT_SEC_AGENT: &str = "HONOR 3.1.13/78";
pub const WEB_LOGIN_URL: &str = "http://gxnu.gx.math168.com/jpkcall/new_ajax/login_ajax.asp";

/// 数苑校园 App v3.1.13 内置 RSA 公钥（登录 userPost 使用）。
pub const LOGIN_PUBLIC_KEY: &str = "-----BEGIN PUBLIC KEY-----
MIGfMA0GCSqGSIb3DQEBAQUAA4GNADCBiQKBgQDOoInKJWPvNdFM9nl7L4zeOABp
QCAOL+nxgMxcfICcxVCAyygqrTTD+OdciOwPjDlGqqlUgiERKM6i6TyOcS5zXNkK
lK4ZCVHUv8E3FXBjHDpN1T91R381Vuf+n+sMoOZ0xot++KgFeQdAjSSk+gpN4zkP
uc6aOfc383+nxh4rwQIDAQAB
-----END PUBLIC KEY-----";

/// App 登录随表单提交的客户端信息（3.1.13 抓包）。
pub const LOGIN_CLIENT: &[(&str, &str)] = &[
    ("entryCode", "gxnu2"),
    ("serialNumber", "HONORBRT-AN00"),
    ("mobileBrandVersion", "HONOR"),
    ("mobileSystemVersion", "Android 17"),
    ("mobileModel", "BRT-AN00"),
    ("appVersion", "3.1.13"),
    ("appBuildNumber", "78"),
    ("clientType", "campus"),
    ("deviceModel", "BRT-AN00"),
    ("loginVer", "v3"),
];

pub const API_SIGNIN: &str = "api/lanapi/login/signin";
pub const API_USERINFO: &str = "api/stuapi/stumember/userinfovo";
pub const API_AUTHSESSION: &str = "api/stuapi/stumember/authsession";
pub const API_MYSCORE2: &str = "api/stuapi/stumember/myscore2";
pub const API_SCOREDETAIL: &str = "api/stuapi/stumember/myscoredetail";
pub const API_APPINFO: &str = "api/stuapi/stumainlan/appInfo";
pub const API_NOTICELIST: &str = "api/stuapi/stumainlan/noticelist";
pub const API_USEREXAMLIST: &str = "api/stuapi/stuuserexam/userexamlist";
pub const API_USERTESTLIST: &str = "api/stuapi/stuusertest/usertestlist";
pub const API_HOMEWORKLIST: &str = "api/stuapi/stuhomework/homeworklist";
pub const API_LOADWORKINFO: &str = "api/stuapi/stupaper/loadworkinfo";
pub const API_LOADWORKSTATUS: &str = "api/stuapi/stupaper/loadworkstatus";
pub const API_LOADWORKRESULT: &str = "api/stuapi/stupaper/loadworkresult";
pub const API_SHAREPOINTS: &str = "api/stuapi/stuselftraining/sharepoints";
pub const API_TITLETYPEBYKNOWLEDGE: &str = "api/stuapi/stuselftraining/titletypebyknowledge";
pub const API_PAPERDETAIL: &str = "api/stuapi/stuselftraining/paperdetail";
pub const API_SUBMITPAPER: &str = "api/stuapi/stuselftraining/submitpaper";
pub const API_CHECKSTATUS: &str = "api/stuapi/stuselftraining/checkstatus";
pub const API_TRAINRECORD: &str = "api/stuapi/stuselftraining/trainrecord";
pub const API_TRAINDETAIL: &str = "api/stuapi/stuselftraining/traindetail";

const LOGIN_OK_GBK: &[u8] = &[181, 199, 194, 188, 179, 201, 185, 166];
const LOGIN_OK_UTF8: &[u8] = "登录成功".as_bytes();

/// 接口错误。`network=true` 表示请求没有拿到 HTTP 响应。
#[derive(Debug, Clone)]
pub struct ApiError {
    pub code: i64,
    pub message: String,
    pub payload: Value,
    pub http_status: Option<u16>,
    pub network: bool,
}

impl ApiError {
    pub fn network(message: impl Into<String>) -> Self {
        Self {
            code: 0,
            message: message.into(),
            payload: Value::Null,
            http_status: None,
            network: true,
        }
    }

    fn api(code: i64, message: String, payload: Value, http_status: Option<u16>) -> Self {
        Self {
            code,
            message,
            payload,
            http_status,
            network: false,
        }
    }
}

impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}] {}", self.code, self.message)
    }
}

/// Python `str(value or "")` 的近似实现，用于接口字段转换。
pub fn json_text(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        Value::Bool(b) => {
            if *b {
                "True".to_string()
            } else {
                "False".to_string()
            }
        }
        Value::Number(n) => n.to_string(),
        Value::Array(_) | Value::Object(_) => serde_json::to_string(v).unwrap_or_default(),
    }
}

/// Python 风格的真值判断。
pub fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().map(|x| x != 0.0).unwrap_or(true),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}

/// 近似 Python `int(float(v))`；无法转换时返回 None。
pub fn int_of(v: &Value) -> Option<i64> {
    match v {
        Value::Null => None,
        Value::Bool(b) => Some(if *b { 1 } else { 0 }),
        Value::Number(n) => n
            .as_i64()
            .or_else(|| n.as_f64().map(|f| f.trunc() as i64)),
        Value::String(s) => {
            let t = s.trim();
            if t.is_empty() {
                return None;
            }
            t.parse::<f64>().ok().map(|f| f.trunc() as i64)
        }
        _ => None,
    }
}

fn truncate_chars(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        s.chars().take(n).collect()
    }
}

fn code_is_200(v: Option<&Value>) -> bool {
    match v {
        Some(Value::Number(n)) => n.as_i64() == Some(200),
        Some(Value::String(s)) => s.trim() == "200",
        _ => false,
    }
}

fn code_as_i64(v: Option<&Value>) -> Option<i64> {
    match v {
        Some(Value::Number(n)) => n
            .as_i64()
            .or_else(|| n.as_f64().map(|f| f.trunc() as i64)),
        Some(Value::String(s)) => s.trim().parse::<i64>().ok(),
        _ => None,
    }
}

/// 数苑部分接口以 code=500 / HTTP 200 返回 token 失效，需要按文案一起判定。
pub fn is_unauthorized_error(code: i64, message: &str, http_status: Option<u16>) -> bool {
    if code == 401 || http_status == Some(401) {
        return true;
    }
    const KEYS: &[&str] = &[
        "授权失败",
        "请重新登录",
        "未登录",
        "登录失效",
        "登录已失效",
        "登录已过期",
        "token失效",
        "token无效",
        "Token失效",
        "Token无效",
    ];
    KEYS.iter().any(|k| message.contains(k))
}

fn parse_json_response(status: u16, text: &str) -> Result<Value, ApiError> {
    serde_json::from_str::<Value>(text).map_err(|_| {
        ApiError::api(
            status as i64,
            format!("非 JSON 响应: {}", truncate_chars(text, 200)),
            Value::String(text.to_string()),
            Some(status),
        )
    })
}

fn api_error_from_payload(js: &Value, status: u16, text: &str) -> ApiError {
    let code = code_as_i64(js.get("code")).unwrap_or(status as i64);
    let msg = js
        .get("message")
        .filter(|v| truthy(v))
        .map(json_text)
        .unwrap_or_else(|| truncate_chars(text, 200));
    ApiError::api(code, msg, js.clone(), Some(status))
}

// ---------------------------------------------------------------------------
// HAR / token
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenCandidate {
    pub token: String,
    pub time: String,
    pub entry: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoginEntry {
    pub user_post: String,
    pub token: String,
    pub time: String,
    pub entry: usize,
}

fn har_start_time(e: &Value) -> String {
    e.get("startedDateTime")
        .filter(|v| truthy(v))
        .map(json_text)
        .unwrap_or_default()
}

fn response_token(e: &Value) -> String {
    let text = e
        .get("response")
        .and_then(|r| r.get("content"))
        .and_then(|c| c.get("text"))
        .and_then(Value::as_str)
        .unwrap_or("");
    let Ok(payload) = serde_json::from_str::<Value>(text) else {
        return String::new();
    };
    let Some(data) = payload.get("data").filter(|d| d.is_object()) else {
        return String::new();
    };
    data.get("token")
        .filter(|v| truthy(v))
        .map(|v| json_text(v).trim().to_string())
        .unwrap_or_default()
}

/// 收集 HAR 中的 token 候选（Authorization 头 + signin 响应体），按时间新→旧去重。
pub fn har_token_candidates_from_obj(har: &Value) -> Vec<TokenCandidate> {
    let entries = har
        .get("log")
        .and_then(|l| l.get("entries"))
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut found: Vec<(String, usize, String)> = Vec::new();
    for (idx, e) in entries.iter().enumerate() {
        let ts = har_start_time(e);
        if let Some(headers) = e
            .get("request")
            .and_then(|r| r.get("headers"))
            .and_then(Value::as_array)
        {
            for h in headers {
                let is_auth = h
                    .get("name")
                    .and_then(Value::as_str)
                    .map(|s| s.eq_ignore_ascii_case("authorization"))
                    .unwrap_or(false);
                if !is_auth {
                    continue;
                }
                let v = h
                    .get("value")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .trim();
                let is_bearer = v
                    .get(..7)
                    .map(|p| p.eq_ignore_ascii_case("bearer "))
                    .unwrap_or(false);
                let t = if is_bearer {
                    v.get(7..).unwrap_or("").trim()
                } else {
                    v
                };
                if !t.is_empty() {
                    found.push((ts.clone(), idx, t.to_string()));
                }
            }
        }
        let token = response_token(e);
        if !token.is_empty() {
            found.push((ts.clone(), idx, token));
        }
    }
    found.sort_by(|a, b| (b.0.as_str(), b.1).cmp(&(a.0.as_str(), a.1)));
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for (time, entry, token) in found {
        if seen.insert(token.clone()) {
            out.push(TokenCandidate {
                token,
                time,
                entry,
            });
        }
    }
    out
}

/// 收集 HAR 中带 userPost 的 signin 请求，按时间新→旧排序。
pub fn har_login_entries_from_obj(har: &Value) -> Vec<LoginEntry> {
    let entries = har
        .get("log")
        .and_then(|l| l.get("entries"))
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut found = Vec::new();
    for (idx, e) in entries.iter().enumerate() {
        let Some(req) = e.get("request") else {
            continue;
        };
        let url = req.get("url").and_then(Value::as_str).unwrap_or("");
        if !url.contains("login/signin") {
            continue;
        }
        let text = req
            .get("postData")
            .and_then(|p| p.get("text"))
            .and_then(Value::as_str)
            .unwrap_or("");
        if text.is_empty() {
            continue;
        }
        let mut fields: HashMap<String, String> = HashMap::new();
        for (k, v) in url::form_urlencoded::parse(text.as_bytes()) {
            fields.insert(k.into_owned(), v.into_owned());
        }
        let user_post = fields
            .get("userPost")
            .map(|s| s.trim().to_string())
            .unwrap_or_default();
        if user_post.is_empty() {
            continue;
        }
        let token = response_token(e);
        found.push(LoginEntry {
            user_post,
            token,
            time: har_start_time(e),
            entry: idx,
        });
    }
    found.sort_by(|a, b| (b.time.as_str(), b.entry).cmp(&(a.time.as_str(), a.entry)));
    found
}

// ---------------------------------------------------------------------------
// 登录加密与网页密码校验
// ---------------------------------------------------------------------------

/// 用内置公钥做 RSA/PKCS#1 v1.5 加密，返回 128 字节密文。
pub fn rsa_public_encrypt(data: &[u8]) -> Result<Vec<u8>, String> {
    let key = RsaPublicKey::from_public_key_pem(LOGIN_PUBLIC_KEY)
        .map_err(|e| format!("公钥解析失败: {e}"))?;
    let k = key.size();
    if data.len() > k.saturating_sub(11) {
        return Err("待加密内容超过 RSA 单块上限".to_string());
    }
    let mut rng = rand::thread_rng();
    key.encrypt(&mut rng, Pkcs1v15Encrypt, data)
        .map_err(|e| format!("RSA 加密失败: {e}"))
}

/// 明文 `{"userName":..,"password":..}` → PKCS#1 v1.5 → Base64。
pub fn encode_user_post(user_name: &str, password: &str) -> Result<String, String> {
    let plain = format!(
        "{{\"userName\":{},\"password\":{}}}",
        serde_json::to_string(user_name).map_err(|e| e.to_string())?,
        serde_json::to_string(password).map_err(|e| e.to_string())?
    );
    let encrypted = rsa_public_encrypt(plain.as_bytes())?;
    Ok(base64::engine::general_purpose::STANDARD.encode(encrypted))
}

async fn signin_request(
    http: &reqwest::Client,
    base: &str,
    user_post: &str,
    timeout: Duration,
    device: Option<&Map<String, Value>>,
) -> Result<Value, ApiError> {
    let mut fields: Vec<(String, String)> = LOGIN_CLIENT
        .iter()
        .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
        .collect();
    if let Some(dev) = device {
        for (k, v) in dev {
            if v.is_null() {
                continue;
            }
            let val = json_text(v);
            if let Some(pair) = fields.iter_mut().find(|(fk, _)| fk == k) {
                pair.1 = val;
            } else {
                fields.push((k.clone(), val));
            }
        }
    }
    let set_or_push = |fields: &mut Vec<(String, String)>, key: &str, val: &str| {
        if let Some(pair) = fields.iter_mut().find(|(fk, _)| fk == key) {
            pair.1 = val.to_string();
        } else {
            fields.push((key.to_string(), val.to_string()));
        }
    };
    set_or_push(&mut fields, "userPost", user_post);
    set_or_push(&mut fields, "token", "");
    let body = url::form_urlencoded::Serializer::new(String::new())
        .extend_pairs(fields.iter().map(|(k, v)| (k.as_str(), v.as_str())))
        .finish();
    let url = format!(
        "{}/{}",
        base.trim_end_matches('/'),
        API_SIGNIN.trim_start_matches('/')
    );
    let resp = http
        .post(&url)
        .header("User-Agent", DEFAULT_UA)
        .header(
            "Content-Type",
            "application/x-www-form-urlencoded; charset=UTF-8",
        )
        .header("sec-sci-agent", DEFAULT_SEC_AGENT)
        .header("Cache-Control", "no-cache")
        .timeout(timeout)
        .body(body)
        .send()
        .await
        .map_err(|e| ApiError::network(format!("网络错误: {e}")))?;
    let status = resp.status().as_u16();
    let raw = resp
        .bytes()
        .await
        .map_err(|e| ApiError::network(format!("网络错误: {e}")))?;
    let text = String::from_utf8_lossy(&raw).into_owned();
    let js = parse_json_response(status, &text)?;
    if !code_is_200(js.get("code")) {
        return Err(api_error_from_payload(&js, status, &text));
    }
    Ok(js
        .get("data")
        .filter(|d| truthy(d))
        .cloned()
        .unwrap_or_else(|| serde_json::json!({})))
}

pub async fn login_with_password(
    http: &reqwest::Client,
    base: &str,
    user_name: &str,
    password: &str,
    timeout: Duration,
    device: Option<&Map<String, Value>>,
) -> Result<Value, ApiError> {
    let user_name = user_name.trim();
    if user_name.is_empty() || password.is_empty() {
        return Err(ApiError::api(400, "请输入学号和密码".to_string(), Value::Null, None));
    }
    let post = encode_user_post(user_name, password)
        .map_err(|e| ApiError::api(400, e, Value::Null, None))?;
    signin_request(http, base, &post, timeout, device).await
}

pub async fn login_with_user_post(
    http: &reqwest::Client,
    base: &str,
    user_post: &str,
    timeout: Duration,
    device: Option<&Map<String, Value>>,
) -> Result<Value, ApiError> {
    let post = user_post.trim();
    if post.is_empty() {
        return Err(ApiError::api(
            400,
            "缺少 App 登录凭证".to_string(),
            Value::Null,
            None,
        ));
    }
    signin_request(http, base, post, timeout, device).await
}

fn contains_bytes(haystack: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() {
        return true;
    }
    haystack.windows(needle.len()).any(|w| w == needle)
}

/// 用学校网页端 CheckLogin 校验账号密码；只判断是否返回「登录成功」，不保存 session。
/// 网络错误返回 `ApiError{network:true}`，调用方不得在失败时重放 userPost。
pub async fn verify_web_password(
    http: &reqwest::Client,
    user_name: &str,
    password: &str,
    timeout: Duration,
) -> Result<bool, ApiError> {
    let query = url::form_urlencoded::Serializer::new(String::new())
        .append_pair("DoType", "CheckLogin")
        .append_pair("username", user_name.trim())
        .append_pair("password", password)
        .append_pair("usertype", "student")
        .finish();
    let url = format!("{}?{}", WEB_LOGIN_URL, query);
    let resp = http
        .post(&url)
        .header("User-Agent", DEFAULT_UA)
        .header("Content-Type", "application/x-www-form-urlencoded")
        .timeout(timeout)
        .body(Vec::new())
        .send()
        .await
        .map_err(|e| ApiError::network(format!("网络错误: {e}")))?;
    let raw = resp
        .bytes()
        .await
        .map_err(|e| ApiError::network(format!("网络错误: {e}")))?;
    let slice = &raw[..raw.len().min(3000)];
    Ok(contains_bytes(slice, LOGIN_OK_GBK) || contains_bytes(slice, LOGIN_OK_UTF8))
}

// ---------------------------------------------------------------------------
// HTTP Client
// ---------------------------------------------------------------------------

pub type RefreshFuture = Pin<Box<dyn Future<Output = Option<String>> + Send>>;
pub type RefreshFn = Arc<dyn Fn(String) -> RefreshFuture + Send + Sync>;

pub struct Client {
    http: reqwest::Client,
    pub token: String,
    pub base: String,
    pub term_id: Option<i64>,
    pub timeout: Duration,
    on_unauthorized: Option<RefreshFn>,
    _app_info: Option<Value>,
}

impl Client {
    pub fn new(
        http: reqwest::Client,
        token: impl Into<String>,
        base: impl Into<String>,
        term_id: Option<i64>,
    ) -> Self {
        Self {
            http,
            token: token.into(),
            base: base.into(),
            term_id,
            timeout: Duration::from_secs(25),
            on_unauthorized: None,
            _app_info: None,
        }
    }

    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    pub fn on_unauthorized(mut self, cb: RefreshFn) -> Self {
        self.on_unauthorized = Some(cb);
        self
    }

    /// `POST application/x-www-form-urlencoded`；token 失效时调用一次 refresh 回调并重试。
    pub async fn post(&mut self, path: &str, fields: &[(&str, &str)]) -> Result<Value, ApiError> {
        let owned: Vec<(String, String)> = fields
            .iter()
            .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
            .collect();
        self.post_pairs(path, owned).await
    }

    pub async fn post_pairs(
        &mut self,
        path: &str,
        fields: Vec<(String, String)>,
    ) -> Result<Value, ApiError> {
        let mut allow_retry = true;
        loop {
            let body = url::form_urlencoded::Serializer::new(String::new())
                .extend_pairs(fields.iter().map(|(k, v)| (k.as_str(), v.as_str())))
                .finish();
            let url = format!(
                "{}/{}",
                self.base.trim_end_matches('/'),
                path.trim_start_matches('/')
            );
            let term = self.term_id.map(|x| x.to_string()).unwrap_or_default();
            let resp = self
                .http
                .post(&url)
                .header("User-Agent", DEFAULT_UA)
                .header("Authorization", format!("Bearer {}", self.token))
                .header(
                    "Content-Type",
                    "application/x-www-form-urlencoded; charset=UTF-8",
                )
                .header("appcurrtermid", term)
                .header("sec-sci-agent", DEFAULT_SEC_AGENT)
                .timeout(self.timeout)
                .body(body)
                .send()
                .await
                .map_err(|e| ApiError::network(format!("网络错误: {e}")))?;
            let status = resp.status().as_u16();
            let raw = resp
                .bytes()
                .await
                .map_err(|e| ApiError::network(format!("网络错误: {e}")))?;
            let text = String::from_utf8_lossy(&raw).into_owned();
            let js = parse_json_response(status, &text)?;
            if code_is_200(js.get("code")) {
                return Ok(js);
            }
            let err = api_error_from_payload(&js, status, &text);
            if allow_retry && is_unauthorized_error(err.code, &err.message, err.http_status) {
                allow_retry = false;
                if let Some(cb) = self.on_unauthorized.clone() {
                    if let Some(new_token) = cb(self.token.clone()).await {
                        let nt = new_token.trim().to_string();
                        if !nt.is_empty() {
                            self.token = nt;
                            continue;
                        }
                    }
                }
            }
            return Err(err);
        }
    }

    pub async fn app_info(&mut self) -> Result<Value, ApiError> {
        if let Some(v) = &self._app_info {
            return Ok(v.clone());
        }
        let js = self.post_pairs(API_APPINFO, Vec::new()).await?;
        let data = js
            .get("data")
            .filter(|d| truthy(d))
            .cloned()
            .unwrap_or_else(|| serde_json::json!({}));
        if self.term_id.unwrap_or(0) == 0 {
            if let Some(curr) = data.get("currTermId").and_then(int_of) {
                if curr != 0 {
                    self.term_id = Some(curr);
                }
            }
        }
        self._app_info = Some(data.clone());
        Ok(data)
    }

    pub async fn term(&mut self) -> Result<i64, ApiError> {
        if self.term_id.unwrap_or(0) == 0 {
            self.app_info().await?;
        }
        Ok(self.term_id.unwrap_or(0))
    }
}

// ---------------------------------------------------------------------------
// JWT / 时间
// ---------------------------------------------------------------------------

/// 仅解码 JWT payload（不验签），失败返回 `{}`。
pub fn jwt_claims(token: &str) -> Value {
    let Some(part) = token.split('.').nth(1) else {
        return serde_json::json!({});
    };
    let mut padded = part.to_string();
    let rem = padded.len() % 4;
    if rem != 0 {
        padded.push_str(&"=".repeat(4 - rem));
    }
    let bytes = base64::engine::general_purpose::URL_SAFE
        .decode(padded.as_bytes())
        .or_else(|_| base64::engine::general_purpose::STANDARD.decode(padded.as_bytes()));
    match bytes {
        Ok(b) => serde_json::from_slice::<Value>(&b).unwrap_or_else(|_| serde_json::json!({})),
        Err(_) => serde_json::json!({}),
    }
}

pub fn fmt_ts(ts: i64) -> String {
    use chrono::TimeZone;
    match chrono::Local.timestamp_opt(ts, 0).single() {
        Some(d) => d.format("%Y-%m-%d %H:%M:%S").to_string(),
        None => ts.to_string(),
    }
}

// ---------------------------------------------------------------------------
// HTML → 纯文本
// ---------------------------------------------------------------------------

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let h = (bytes[i + 1] as char).to_digit(16);
            let l = (bytes[i + 2] as char).to_digit(16);
            if let (Some(h), Some(l)) = (h, l) {
                out.push((h * 16 + l) as u8);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn char_from_codepoint(cp: u32) -> String {
    char::from_u32(cp)
        .map(|c| c.to_string())
        .unwrap_or_else(|| "\u{fffd}".to_string())
}

fn named_entity(name: &str) -> Option<&'static str> {
    Some(match name {
        "amp" => "&",
        "lt" => "<",
        "gt" => ">",
        "quot" => "\"",
        "apos" => "'",
        "nbsp" => "\u{a0}",
        "ensp" => "\u{2002}",
        "emsp" => "\u{2003}",
        "thinsp" => "\u{2009}",
        "middot" => "·",
        "hellip" => "…",
        "mdash" => "—",
        "ndash" => "–",
        "lsquo" => "‘",
        "rsquo" => "’",
        "ldquo" => "“",
        "rdquo" => "”",
        "times" => "×",
        "divide" => "÷",
        "plusmn" => "±",
        "le" => "≤",
        "ge" => "≥",
        "ne" => "≠",
        "deg" => "°",
        "copy" => "©",
        "reg" => "®",
        "micro" => "µ",
        "alpha" => "α",
        "beta" => "β",
        "gamma" => "γ",
        "delta" => "δ",
        "theta" => "θ",
        "lambda" => "λ",
        "mu" => "μ",
        "pi" => "π",
        "sigma" => "σ",
        "phi" => "φ",
        "omega" => "ω",
        "Delta" => "Δ",
        "Sigma" => "Σ",
        "Omega" => "Ω",
        "int" => "∫",
        "sum" => "∑",
        "radic" => "√",
        "infin" => "∞",
        "asymp" => "≈",
        _ => return None,
    })
}

fn decode_entities(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(idx) = rest.find('&') {
        out.push_str(&rest[..idx]);
        let after = &rest[idx + 1..];
        let mut handled = false;
        if let Some(semi) = after.find(';') {
            let name = &after[..semi];
            if !name.is_empty() && name.len() <= 32 {
                if let Some(hex) = name.strip_prefix("#x").or_else(|| name.strip_prefix("#X")) {
                    if let Ok(cp) = u32::from_str_radix(hex, 16) {
                        out.push_str(&char_from_codepoint(cp));
                        rest = &after[semi + 1..];
                        handled = true;
                    }
                } else if let Some(dec) = name.strip_prefix('#') {
                    if let Ok(cp) = dec.parse::<u32>() {
                        out.push_str(&char_from_codepoint(cp));
                        rest = &after[semi + 1..];
                        handled = true;
                    }
                } else if let Some(repl) = named_entity(name) {
                    out.push_str(repl);
                    rest = &after[semi + 1..];
                    handled = true;
                }
            }
        }
        if !handled {
            out.push('&');
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

fn find_tag_end(s: &str, start: usize) -> Option<usize> {
    let bytes = s.as_bytes();
    let mut quote: Option<u8> = None;
    let mut i = start + 1;
    while i < bytes.len() {
        let b = bytes[i];
        match quote {
            Some(q) => {
                if b == q {
                    quote = None;
                }
            }
            None => {
                if b == b'"' || b == b'\'' {
                    quote = Some(b);
                } else if b == b'>' {
                    return Some(i);
                }
            }
        }
        i += 1;
    }
    None
}

fn parse_start_tag(inner: &str) -> (String, HashMap<String, String>) {
    let bytes = inner.as_bytes();
    let mut i = 0;
    let is_ws = |b: u8| b.is_ascii_whitespace();
    while i < bytes.len() && is_ws(bytes[i]) {
        i += 1;
    }
    if i >= bytes.len() || bytes[i] == b'!' || bytes[i] == b'?' || bytes[i] == b'/' {
        return (String::new(), HashMap::new());
    }
    let name_start = i;
    while i < bytes.len() && !is_ws(bytes[i]) && bytes[i] != b'/' && bytes[i] != b'>' {
        i += 1;
    }
    let tag = inner[name_start..i].to_ascii_lowercase();
    let mut attrs = HashMap::new();
    loop {
        while i < bytes.len() && is_ws(bytes[i]) {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] == b'/' || bytes[i] == b'>' {
            break;
        }
        let an_start = i;
        while i < bytes.len()
            && !is_ws(bytes[i])
            && bytes[i] != b'='
            && bytes[i] != b'/'
            && bytes[i] != b'>'
        {
            i += 1;
        }
        if i == an_start {
            i += 1;
            continue;
        }
        let aname = inner[an_start..i].to_ascii_lowercase();
        while i < bytes.len() && is_ws(bytes[i]) {
            i += 1;
        }
        let mut avalue = String::new();
        if i < bytes.len() && bytes[i] == b'=' {
            i += 1;
            while i < bytes.len() && is_ws(bytes[i]) {
                i += 1;
            }
            if i < bytes.len() && (bytes[i] == b'"' || bytes[i] == b'\'') {
                let q = bytes[i];
                i += 1;
                let vs = i;
                while i < bytes.len() && bytes[i] != q {
                    i += 1;
                }
                avalue = decode_entities(&inner[vs..i]);
                if i < bytes.len() {
                    i += 1;
                }
            } else {
                let vs = i;
                while i < bytes.len() && !is_ws(bytes[i]) && bytes[i] != b'>' {
                    i += 1;
                }
                avalue = decode_entities(&inner[vs..i]);
            }
        }
        attrs.insert(aname, avalue);
    }
    (tag, attrs)
}

fn normalize_html_text(parts: &str) -> String {
    let replaced = parts.replace('\u{a0}', " ");
    let chars: Vec<char> = replaced.chars().collect();
    let mut out = String::with_capacity(replaced.len());
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if matches!(c, ' ' | '\t' | '\r' | '\x0c' | '\x0b') {
            out.push(' ');
            while i < chars.len() && matches!(chars[i], ' ' | '\t' | '\r' | '\x0c' | '\x0b') {
                i += 1;
            }
            continue;
        }
        if c == '\n' {
            let mut j = i + 1;
            let mut last_nl: Option<usize> = None;
            while j < chars.len() && chars[j].is_whitespace() {
                if chars[j] == '\n' {
                    last_nl = Some(j);
                }
                j += 1;
            }
            out.push('\n');
            i = match last_nl {
                Some(k) => k + 1,
                None => i + 1,
            };
            continue;
        }
        out.push(c);
        i += 1;
    }
    out.trim().to_string()
}

/// 把题干 HTML 转纯文本：保留 MathType iframe 的 URL 编码 title 为 `$LaTeX$`。
pub fn html_to_text(input: &str) -> String {
    if input.is_empty() {
        return String::new();
    }
    let bytes = input.as_bytes();
    let len = bytes.len();
    let mut parts = String::new();
    let mut i = 0;
    while i < len {
        if bytes[i] == b'<' {
            if input[i..].starts_with("<!--") {
                if let Some(e) = input[i + 4..].find("-->") {
                    i = i + 4 + e + 3;
                    continue;
                }
                break;
            }
            let Some(gt) = find_tag_end(input, i) else {
                parts.push_str(&decode_entities(&input[i..]));
                break;
            };
            let inner = &input[i + 1..gt];
            if inner.starts_with('/') {
                i = gt + 1;
                continue;
            }
            let (tag, attrs) = parse_start_tag(inner);
            if !tag.is_empty() {
                match tag.as_str() {
                    "iframe" => {
                        if let Some(t) = attrs.get("title") {
                            if !t.is_empty() {
                                parts.push_str(" $");
                                parts.push_str(&percent_decode(t));
                                parts.push_str("$ ");
                            }
                        }
                    }
                    "br" => parts.push('\n'),
                    "p" | "div" | "li" | "tr" => parts.push('\n'),
                    "img" => {
                        if let Some(alt) = attrs.get("alt") {
                            if !alt.is_empty() {
                                parts.push_str(" [");
                                parts.push_str(alt);
                                parts.push_str("] ");
                            }
                        }
                    }
                    _ => {}
                }
                if tag == "script" || tag == "style" {
                    let rest = &input[gt + 1..];
                    let lower = rest.to_ascii_lowercase();
                    let needle = format!("</{}", tag);
                    if let Some(pos) = lower.find(&needle) {
                        if pos > 0 {
                            parts.push_str(&decode_entities(&rest[..pos]));
                        }
                        if let Some(end) = find_tag_end(input, gt + 1 + pos) {
                            i = end + 1;
                        } else {
                            break;
                        }
                        continue;
                    } else {
                        parts.push_str(&decode_entities(rest));
                        break;
                    }
                }
            }
            i = gt + 1;
            continue;
        }
        let next = input[i..].find('<').map(|x| i + x).unwrap_or(len);
        parts.push_str(&decode_entities(&input[i..next]));
        i = next;
    }
    normalize_html_text(&parts)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn har_tokens_sorted_newest_first_and_deduped() {
        let har = json!({
            "log": {"entries": [
                {
                    "startedDateTime": "2026-01-01T10:00:00.000Z",
                    "request": {"headers": [
                        {"name": "Authorization", "value": "Bearer tok-old"},
                        {"name": "authorization", "value": "tok-old"}
                    ]},
                    "response": {"content": {"text": "{\"data\":{\"token\":\"tok-old\"}}"}}
                },
                {
                    "startedDateTime": "2026-01-01T11:00:00.000Z",
                    "request": {"headers": [{"name": "Authorization", "value": "Bearer tok-new"}]},
                    "response": {"content": {"text": "{\"data\":{\"token\":\"tok-new\"}}"}}
                },
                {
                    "startedDateTime": "2026-01-01T11:00:00.000Z",
                    "request": {"headers": []},
                    "response": {"content": {"text": "{\"data\":{\"token\":\"tok-later\"}}"}}
                }
            ]}
        });
        let c = har_token_candidates_from_obj(&har);
        let tokens: Vec<&str> = c.iter().map(|x| x.token.as_str()).collect();
        assert_eq!(tokens, vec!["tok-later", "tok-new", "tok-old"]);
        assert_eq!(c[0].entry, 2);
    }

    #[test]
    fn har_login_entries_parse_form_and_sort() {
        let har = json!({
            "log": {"entries": [
                {
                    "startedDateTime": "2026-01-01T10:00:00.000Z",
                    "request": {
                        "url": "http://example.invalid/campusapp/api/lanapi/login/signin",
                        "postData": {"text": "entryCode=gxnu2&userPost=ZmFrZS1vbGQ%3D&token="}
                    },
                    "response": {"content": {"text": "{\"data\":{\"token\":\"tok-old\"}}"}}
                },
                {
                    "startedDateTime": "2026-01-01T11:00:00.000Z",
                    "request": {
                        "url": "http://example.invalid/campusapp/api/lanapi/login/signin",
                        "postData": {"text": "userPost=ZmFrZS1uZXc%3D"}
                    },
                    "response": {"content": {"text": "not-json"}}
                },
                {
                    "startedDateTime": "2026-01-01T12:00:00.000Z",
                    "request": {"url": "http://example.invalid/other", "postData": {"text": "userPost=x"}}
                }
            ]}
        });
        let e = har_login_entries_from_obj(&har);
        assert_eq!(e.len(), 2);
        assert_eq!(e[0].user_post, "ZmFrZS1uZXc=");
        assert_eq!(e[0].token, "");
        assert_eq!(e[1].user_post, "ZmFrZS1vbGQ=");
        assert_eq!(e[1].token, "tok-old");
        assert_eq!(e[1].entry, 0);
    }

    #[test]
    fn html_to_text_handles_mathtype_and_whitespace() {
        let s = " <p>求&nbsp;&nbsp;<iframe title=\"%5Cint%5Cmathrm%7Ba%7D%20dx\"></iframe></p><p>A &amp; B<br>C</p> <img alt=\"图形\"> ";
        let out = html_to_text(s);
        assert!(out.contains("$\\int\\mathrm{a} dx$"), "got: {out:?}");
        assert!(out.contains("A & B\nC"), "got: {out:?}");
        assert!(out.contains("[图形]"), "got: {out:?}");
        assert!(!out.contains("<p>"));
        assert!(!out.contains("&nbsp;"));
    }

    #[test]
    fn html_to_text_decodes_numeric_entities_and_ignores_script_tags() {
        let out = html_to_text("<div>&#x4E2D;&#25991; &lt;ok&gt;</div><script>var x = '<b>';</script>");
        assert!(out.starts_with("中文 <ok>"), "got: {out:?}");
        assert!(out.contains("var x = '<b>';"), "got: {out:?}");
    }

    #[test]
    fn jwt_claims_extracts_payload_without_verifying() {
        use base64::engine::general_purpose::URL_SAFE_NO_PAD;
        let payload = URL_SAFE_NO_PAD.encode(br#"{"exp":4102444800,"userId":"u1"}"#);
        let token = format!("e30.{payload}.sig");
        let c = jwt_claims(&token);
        assert_eq!(c["exp"], json!(4102444800i64));
        assert_eq!(c["userId"], json!("u1"));
        assert_eq!(jwt_claims("not-a-jwt"), json!({}));
    }

    #[test]
    fn rsa_encode_user_post_is_128_bytes_base64() {
        let b64 = encode_user_post("20260001", "fake-pass").unwrap();
        let raw = base64::engine::general_purpose::STANDARD.decode(b64).unwrap();
        assert_eq!(raw.len(), 128);
        let long = "x".repeat(200);
        assert!(encode_user_post("20260001", &long).is_err());
    }

    #[test]
    fn unauthorized_error_detection() {
        assert!(is_unauthorized_error(401, "x", Some(200)));
        assert!(is_unauthorized_error(500, "请重新登录", Some(200)));
        assert!(is_unauthorized_error(1, "ok", Some(401)));
        assert!(!is_unauthorized_error(500, "服务器繁忙", Some(200)));
    }
}
