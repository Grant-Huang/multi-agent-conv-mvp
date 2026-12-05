//! S4a 人凭证与 agent 隔离（#742，D-93；契约 [identity-and-approval](../../docs/contracts/identity-and-approval.md) B1/B5）。
//!
//! 批准类接口只认人的浏览器会话凭证：人在浏览器输入只有本人知道的配对码（服务端只存
//! argon2id 哈希），换取 HttpOnly、SameSite=Strict 的会话 cookie（24 小时滑动过期），
//! 并校验 Origin 同源。agent 子进程拿不到这个凭证：不进环境变量、不写入 agent 可读的
//! 工作目录、日志不打印。防的是 agent 按指令或被提示注入后用普通 HTTP 调批准接口；
//! 不防能读本机浏览器存储或进程内存的恶意程序（残余风险，见方案 #742）。
//!
//! 测试兼容（契约 B4）：`test_fixtures = true` 的显式测试模式直接放行夹具身份，
//! 现有用例断言不变。方案全文与用户批准记录见 #742（2026-12-05）。

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;
use axum::extract::Request;
use axum::http::{header, HeaderValue, StatusCode};
use axum::middleware::Next;
use axum::response::{Html, IntoResponse, Response};
use serde::Deserialize;
use serde_json::json;
use uuid::Uuid;

/// 会话 cookie 名
pub const COOKIE_NAME: &str = "agentdeck_human";
/// 登录端点（换 cookie）；本身不要求 cookie，但同样要求 Origin 同源 + 限速
pub const LOGIN_PATH: &str = "/api/desktop/v1/human-session";
/// 最小解锁页（第 1 线会换成正式界面；本页保证服务端实现可独立验收）
pub const UNLOCK_PAGE_PATH: &str = "/human-session";
/// 会话有效期：24 小时滑动过期（用户 2026-12-05 拍板）+ 服务重启全失效（会话只在内存）
const SESSION_TTL: Duration = Duration::from_secs(24 * 3600);
/// 配对码：12 字符（4-4-4 分组），32 个无易混淆字符 = 60 位熵。
/// 方案稿写 8 位（40 位）；实现取 12 位——离线爆破 argon2id 哈希从"边缘可行"降到"不可行"，
/// 输入负担可接受（一次配对长期使用）。
const CODE_GROUPS: usize = 3;
const CODE_GROUP_LEN: usize = 4;
/// 32 个无易混淆字符（去 I/L/O/0/1）；字节取模 32 无偏（256 = 32×8）
const CODE_ALPHABET: &[u8] = b"ABCDEFGHJKMNPQRSTUVWXYZ23456789";
/// 连续失败 5 次后锁定，指数退避（30s 起、倍增、封顶 1 小时）
const MAX_FAILURES: u32 = 5;
const BACKOFF_BASE: Duration = Duration::from_secs(30);
const BACKOFF_CAP: Duration = Duration::from_secs(3600);
/// 哈希文件名（持久模式：与数据库同目录；0600）
const HASH_FILE: &str = "access_code.hash";

/// 上闸路由清单（方法，路径模式；`{x}` 匹配任意一段）。
/// 这是唯一的权威清单：门 [`gate`] 按它匹配请求；RT-IDAPPR-12 按它核对源码注册，
/// 以后新加批准接口漏挂闸 = CI 红。覆盖范围与理由见 #742 方案第一节。
pub(crate) const GATED_ROUTES: &[(&str, &str)] = &[
    ("POST", "/api/tasks/{id}/approve"),
    ("POST", "/api/tasks/{id}/review-verdict"),
    ("POST", "/api/agents/proposals/{id}/apply"),
    ("POST", "/api/desktop/v1/approvals/{id}/decide"),
    ("POST", "/api/desktop/v1/approvals/{id}/execute"),
    ("POST", "/api/desktop/v1/approvals/{id}/bump"),
    ("POST", "/api/desktop/v1/approvals/{id}/ack-unknown"),
    ("POST", "/api/desktop/v1/approvals/{id}/expire"),
    ("POST", "/api/desktop/v1/tasks/{id}/approvals/reset"),
    ("POST", "/api/mom/desk/cases/{id}/approve"),
    ("POST", "/api/world/approve"),
    ("POST", "/api/world/des/execute"),
    ("POST", "/api/world/des/confirm"),
    ("POST", "/api/world/mock/execute"),
    ("POST", "/api/world/mock/confirm"),
    ("POST", "/api/world/mock/ops/approve"),
    ("POST", "/api/world/prod/execute"),
    ("POST", "/api/world/des/ops/approve-execute"),
    ("POST", "/api/world/{BACKEND}/execute"),
    ("POST", "/api/desktop/v1/memories/{id}/confirm"),
    ("POST", "/api/admission/agents/{id}/approve"),
];

/// 判断 (方法, 请求路径) 是否命中上闸清单
pub(crate) fn is_gated(method: &str, path: &str) -> bool {
    let path = path.trim_end_matches('/');
    GATED_ROUTES
        .iter()
        .any(|(m, pat)| *m == method && pat_match(pat, path))
}

/// 路径模式匹配：段数相同，`{x}` 段匹配任意非空段，其余按字面比较
fn pat_match(pattern: &str, path: &str) -> bool {
    let pattern = pattern.trim_end_matches('/');
    let path = path.trim_end_matches('/');
    if pattern.split('/').count() != path.split('/').count() {
        return false;
    }
    pattern
        .split('/')
        .zip(path.split('/'))
        .all(|(ps, as_)| ps.starts_with('{') || ps == as_)
}

/// 人凭证状态：配对码哈希 + 内存会话表 + 登录限速。
/// 会话只在内存（重启全失效）；持久模式的哈希文件在数据库同目录（0600），
/// `reset-access-code` 子进程换码换代数号后，运行中服务的旧会话在下一次请求即失效。
pub struct HumanGate {
    inner: Mutex<GateInner>,
    /// 生产（非夹具）模式下额外允许的 Origin（开发模式 vite 代理等）；空 = 仅同源
    allowed_origins: Vec<String>,
    /// 契约 B4：显式测试模式直接放行夹具身份
    pub(crate) test_fixtures: bool,
    /// 持久模式的哈希文件；None = 临时门（会话与配对码只在内存，测试 / 兼容入口用）
    hash_path: Option<PathBuf>,
}

struct GateInner {
    /// 临时门的当前代号；持久门以文件为准（此字段仅作回退初值）
    gen: u64,
    /// 临时门的配对码哈希（PHC 格式）；持久门每次从文件读
    hash: Option<String>,
    /// token → (代号, 过期时刻)
    sessions: HashMap<String, (u64, Instant)>,
    /// 首次生成 / 重置产生的明码；只能取一次（显示给本人，不落盘不进日志）
    fresh_code: Option<String>,
    /// 登录连续失败计数与锁定期
    failures: u32,
    locked_until: Option<Instant>,
}

impl HumanGate {
    /// 打开人凭证门。`dir = Some(...)` 时持久化哈希到 `<dir>/access_code.hash`
    /// （不存在则生成新配对码；明码只能经 [`Self::take_fresh_code`] 取一次）；
    /// `None` 时全部在内存（兼容入口 `api()`，测试不落盘）。
    pub fn open(dir: Option<&Path>) -> anyhow::Result<Self> {
        let hash_path = match dir {
            Some(d) => {
                std::fs::create_dir_all(d)?;
                Some(d.join(HASH_FILE))
            }
            None => None,
        };
        let (gen, hash, fresh_code) = match &hash_path {
            Some(p) if p.exists() => {
                let (g, h) = read_hash_file(p)?;
                (g, Some(h), None)
            }
            Some(p) => {
                let (code, phc) = new_code_hash()?;
                write_hash_file(p, 1, &phc)?;
                (1, Some(phc), Some(code))
            }
            None => {
                let (code, phc) = new_code_hash()?;
                (1, Some(phc), Some(code))
            }
        };
        Ok(Self {
            inner: Mutex::new(GateInner {
                gen,
                hash,
                sessions: HashMap::new(),
                fresh_code,
                failures: 0,
                locked_until: None,
            }),
            allowed_origins: Vec::new(),
            test_fixtures: false,
            hash_path,
        })
    }

    /// 生产配置：允许的额外 Origin 与夹具开关（api_with_gate 装配时调用）
    pub fn with_config(mut self, allowed_origins: Vec<String>, test_fixtures: bool) -> Self {
        self.allowed_origins = allowed_origins;
        self.test_fixtures = test_fixtures;
        self
    }

    /// 取首次生成 / 最近一次重置的明码（只能取一次；显示给本人后即丢弃）
    pub fn take_fresh_code(&self) -> Option<String> {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .fresh_code
            .take()
    }

    /// 重置配对码：换代数、换哈希、清内存会话；新明码经 [`Self::take_fresh_code`] 取。
    /// 子进程（`reset-access-code` 子命令）与运行中服务共用同一文件：文件代数变化后，
    /// 服务里的旧会话在下一次上闸请求即失效（会话携带代号，门每次读文件的代号比对）。
    pub fn reset_code(&self) -> anyhow::Result<()> {
        let (code, phc) = new_code_hash()?;
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let next_gen = match &self.hash_path {
            Some(p) => {
                let old = read_hash_file(p).map(|(g, _)| g).unwrap_or(inner.gen);
                write_hash_file(p, old + 1, &phc)?;
                old + 1
            }
            None => inner.gen + 1,
        };
        inner.gen = next_gen;
        inner.hash = Some(phc);
        inner.sessions.clear();
        inner.failures = 0;
        inner.locked_until = None;
        inner.fresh_code = Some(code);
        Ok(())
    }

    /// 当前代号：持久门读文件（子进程重置后立即生效），临时门用内存值。
    /// 调用方不得在持有 `inner` 锁时调用（临时门路径会再取锁）。
    fn current_gen(&self) -> u64 {
        match &self.hash_path {
            Some(p) => read_hash_file(p).map(|(g, _)| g).unwrap_or(0),
            None => self.inner.lock().unwrap_or_else(|e| e.into_inner()).gen,
        }
    }

    /// 校验配对码（带限速）。成功时登记会话并返回 token；失败返回 HTTP 状态码与白话。
    fn login(&self, code: &str) -> Result<String, (StatusCode, &'static str)> {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(until) = inner.locked_until {
            if Instant::now() < until {
                return Err((StatusCode::TOO_MANY_REQUESTS, "尝试过多，请稍后再试"));
            }
        }
        let phc = match &self.hash_path {
            Some(p) => read_hash_file(p).ok().map(|(_, h)| h),
            None => inner.hash.clone(),
        };
        let ok = phc.as_deref().is_some_and(|phc| verify_code(phc, code));
        if !ok {
            inner.failures += 1;
            if inner.failures >= MAX_FAILURES {
                let shift = (inner.failures - MAX_FAILURES).min(8);
                let backoff = BACKOFF_BASE
                    .checked_mul(1u32 << shift)
                    .unwrap_or(BACKOFF_CAP);
                inner.locked_until = Some(Instant::now() + backoff.min(BACKOFF_CAP));
            }
            return Err((StatusCode::UNAUTHORIZED, "配对码不正确"));
        }
        inner.failures = 0;
        inner.locked_until = None;
        let gen = match &self.hash_path {
            Some(p) => read_hash_file(p).map(|(g, _)| g).unwrap_or(inner.gen),
            None => inner.gen,
        };
        let token = new_token();
        inner
            .sessions
            .insert(token.clone(), (gen, Instant::now() + SESSION_TTL));
        Ok(token)
    }

    /// 上闸请求的会话检查：cookie 有效、未过期、代号与当前一致；顺带滑动过期。
    /// `Some(resp)` = 拒绝（直接返回给调用方）；`None` = 放行。
    fn check_session(&self, req: &Request) -> Option<Response> {
        let Some(token) = cookie_token(req) else {
            return Some(reject(
                StatusCode::UNAUTHORIZED,
                "需要人凭证：请在浏览器里解锁批准操作",
            ));
        };
        // 先读代号（持久门读文件；不得在持有 inner 锁时做）
        let gen = self.current_gen();
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let now = Instant::now();
        inner.sessions.retain(|_, (_, exp)| *exp > now);
        match inner.sessions.get_mut(&token) {
            Some((entry_gen, exp)) if *entry_gen == gen && *exp > now => {
                *exp = now + SESSION_TTL; // 滑动过期
                None
            }
            _ => Some(reject(
                StatusCode::UNAUTHORIZED,
                "会话无效或已失效：请重新解锁",
            )),
        }
    }

    /// Origin 同源校验：Origin 必须存在，且 host[:port] 与请求 Host 一致（或配置白名单内）
    fn origin_allowed(&self, req: &Request) -> bool {
        let Some(origin) = req
            .headers()
            .get(header::ORIGIN)
            .and_then(|v| v.to_str().ok())
        else {
            return false;
        };
        let Some(host) = origin.split("://").nth(1) else {
            return false;
        };
        let host = host.trim_end_matches('/');
        if let Some(req_host) = req
            .headers()
            .get(header::HOST)
            .and_then(|v| v.to_str().ok())
        {
            if host.eq_ignore_ascii_case(req_host) {
                return true;
            }
        }
        self.allowed_origins
            .iter()
            .any(|a| a.eq_ignore_ascii_case(host))
    }
}

/// 上闸中间件（供 `middleware::from_fn` 使用；门实例经 extensions 注入，
/// 见 [`gate_layer`]）。
pub async fn gate(req: Request, next: Next, gate: Arc<HumanGate>) -> Response {
    if gate.test_fixtures {
        return next.run(req).await;
    }
    let path = req.uri().path().to_string();
    let method = req.method().as_str().to_string();
    let is_login = path == LOGIN_PATH;
    if !is_login && !is_gated(&method, &path) {
        return next.run(req).await;
    }
    if !gate.origin_allowed(&req) {
        return reject(StatusCode::FORBIDDEN, "Origin 不被允许（需本机同源页面）");
    }
    if is_login {
        return next.run(req).await;
    }
    if let Some(resp) = gate.check_session(&req) {
        return resp;
    }
    next.run(req).await
}

/// `middleware::from_fn` 入口：从 extensions 取出门实例（`api_with_gate` /
/// `main.rs` 以 `.layer(Extension(gate))` 注入，且该层必须在本层外侧）。
pub async fn gate_layer(req: Request, next: Next) -> Response {
    let Some(h) = req.extensions().get::<Arc<HumanGate>>().cloned() else {
        return reject(StatusCode::INTERNAL_SERVER_ERROR, "人凭证门未装配");
    };
    gate(req, next, h).await
}

#[derive(Deserialize)]
pub struct LoginBody {
    pub code: String,
}

/// 登录：配对码换会话 cookie。响应体也带 token（同源响应；与 cookie 内容等价）
pub async fn login(
    axum::Extension(gate): axum::Extension<Arc<HumanGate>>,
    axum::Json(body): axum::Json<LoginBody>,
) -> Response {
    match gate.login(&body.code) {
        Ok(token) => {
            let cookie = format!(
                "{COOKIE_NAME}={token}; HttpOnly; SameSite=Strict; Path=/; Max-Age={}",
                SESSION_TTL.as_secs()
            );
            (
                StatusCode::OK,
                [(
                    header::SET_COOKIE,
                    HeaderValue::from_str(&cookie).unwrap_or(HeaderValue::from_static("")),
                )],
                axum::Json(json!({ "token": token, "ok": true })),
            )
                .into_response()
        }
        Err((status, msg)) => (status, axum::Json(json!({ "error": msg }))).into_response(),
    }
}

/// 最小解锁页（占位；正式界面随第 1 线配合）
pub async fn unlock_page() -> Html<&'static str> {
    Html(
        r#"<!doctype html><html lang="zh"><meta charset="utf-8">
<title>解锁批准操作</title>
<body style="font-family:system-ui;max-width:24rem;margin:4rem auto">
<h2>解锁批准操作</h2>
<p>输入服务器控制台显示的配对码，24 小时内无需重复输入。</p>
<form onsubmit="return doLogin()">
<input id="code" placeholder="XXXX-XXXX-XXXX" autocomplete="off" style="width:100%;padding:.5rem">
<button style="margin-top:.5rem;padding:.5rem 1.5rem">解锁</button>
</form>
<p id="msg"></p>
<script>
async function doLogin(){
  const r = await fetch('/api/desktop/v1/human-session',{method:'POST',headers:{'content-type':'application/json'},body:JSON.stringify({code:document.getElementById('code').value.trim()})});
  document.getElementById('msg').textContent = r.ok ? '已解锁，可返回继续操作。' : '配对码不正确或尝试过多。';
  return false;
}
</script>"#,
    )
}

// ───────────── 配对码与哈希 ─────────────

/// 随机字节：UUID v4 = 122 位真随机（uuid crate 经系统熵源），拼接到所需长度
fn random_bytes(n: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(n);
    while out.len() < n {
        out.extend_from_slice(Uuid::new_v4().as_bytes());
    }
    out.truncate(n);
    out
}

fn new_code_hash() -> anyhow::Result<(String, String)> {
    let code = format_code(&random_bytes(CODE_GROUPS * CODE_GROUP_LEN));
    let salt = SaltString::encode_b64(&random_bytes(16))
        .map_err(|e| anyhow::anyhow!("盐生成失败：{e}"))?;
    let phc = Argon2::default()
        .hash_password(code.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| anyhow::anyhow!("配对码哈希失败：{e}"))?;
    Ok((code, phc))
}

fn format_code(bytes: &[u8]) -> String {
    let chars: Vec<char> = bytes
        .iter()
        .map(|b| CODE_ALPHABET[(*b % CODE_ALPHABET.len() as u8) as usize] as char)
        .collect();
    (0..CODE_GROUPS)
        .map(|g| {
            chars[g * CODE_GROUP_LEN..(g + 1) * CODE_GROUP_LEN]
                .iter()
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("-")
}

fn verify_code(phc: &str, code: &str) -> bool {
    match PasswordHash::new(phc) {
        // 库内恒时比较
        Ok(parsed) => Argon2::default()
            .verify_password(code.as_bytes(), &parsed)
            .is_ok(),
        Err(_) => false,
    }
}

fn new_token() -> String {
    random_bytes(32)
        .iter()
        .map(|x| format!("{x:02x}"))
        .collect()
}

fn read_hash_file(p: &Path) -> anyhow::Result<(u64, String)> {
    let text = std::fs::read_to_string(p)?;
    let mut gen = 0u64;
    let mut phc = String::new();
    for line in text.lines() {
        if let Some(g) = line.strip_prefix("gen=") {
            gen = g.trim().parse().unwrap_or(0);
        } else if !line.is_empty() && !line.starts_with('#') {
            phc = line.to_string();
        }
    }
    if phc.is_empty() {
        anyhow::bail!("哈希文件缺少哈希行：{}", p.display());
    }
    Ok((gen, phc))
}

fn write_hash_file(p: &Path, gen: u64, phc: &str) -> anyhow::Result<()> {
    let text = format!(
        "# AgentDeck 人凭证（配对码的 argon2id 哈希）。删除本文件并重启可重新配对；请勿把明码写入任何文件。\ngen={gen}\n{phc}\n"
    );
    std::fs::write(p, text)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

// ───────────── cookie / Origin / 响应 ─────────────

fn cookie_token(req: &Request) -> Option<String> {
    let raw = req.headers().get(header::COOKIE)?.to_str().ok()?;
    for pair in raw.split(';') {
        let pair = pair.trim();
        if let Some(v) = pair
            .strip_prefix(COOKIE_NAME)
            .and_then(|r| r.strip_prefix('='))
        {
            return Some(v.to_string());
        }
    }
    None
}

fn reject(status: StatusCode, msg: &str) -> Response {
    (status, axum::Json(json!({ "error": msg }))).into_response()
}

// ───────────── RT-IDAPPR-12：路由完整性守卫 ─────────────

/// 源码扫描结论：`scanned_routes` = 扫到的 POST /api 路由数；
/// `unguarded` = 命中批准类关键词、但既不在上闸清单也未登记例外的路由。
pub struct GuardVerdict {
    pub scanned_routes: usize,
    pub unguarded: Vec<String>,
}

/// 关键词命中但明确不闸的路径与理由（新条目必须在注释里写明理由与提请确认的单号）
const GUARD_EXEMPT: &[&str] = &[
    // 登录端点本身：靠 Origin 校验 + 限速，不要求会话 cookie
    LOGIN_PATH,
    // 故障注入 / 测试控件端点（提请第 3 线随 S4a 复核，#742 方案第一节）
    "/api/world/des/test/bump-plan-revision",
    "/api/world/prod/test/expire-cursor",
    // 语音播放状态重置，非批准语义
    "/api/desktop/v1/tasks/{id}/voice/reset",
    // 准入生命周期状态变化（提请第 5 线确认是否随 S4a 上闸，#717 会签）
    "/api/admission/agents/{id}/revoke",
    "/api/admission/agents/{id}/activate",
    "/api/admission/agents/{id}/contract",
    // 运营处置决定（提请第 3 线确认是否属业务写批准，#717 会签）
    "/api/mom/reviews/{case_id}/decision",
    // 证据注记撤回（#347 更正注记类，用户对自己记录的管理，非批准语义）
    "/api/desktop/v1/evidence/{id}/revoke",
    // 任务交接状态重置（语音交接调试面，非批准语义）
    "/api/desktop/v1/tasks/{id}/handoff/reset",
    // 夹具重置端点：仅 test_fixtures=true 时挂载（B4），生产不可达
    "/api/desktop/v1/memories/fixture/reset",
    "/api/desktop/v1/assistant/messages/fixture/reset",
    "/api/desktop/v1/snapshot/fixture/reset",
    // 内省发现的人工标注（第 5 线面；提请第 5 线确认是否随 S4a 上闸，#717 会签）
    "/api/introspection/findings/{id}/verdict",
];

const SENSITIVE_KEYWORDS: &[&str] = &[
    "approve", "confirm", "decide", "apply", "execute", "verdict", "reset", "expire", "bump",
    "ack", "revoke", "activate", "contract",
];

/// 扫描源码里全部 `.route("…", post(…))` 注册，核对批准类关键词路由都上了闸。
/// 结构性防漏：新加批准接口忘挂闸 = 本测试红。
pub fn route_guard_verdict(src_dir: &Path) -> GuardVerdict {
    let mut scanned = 0usize;
    let mut unguarded = Vec::new();
    let mut files = Vec::new();
    collect_rs(src_dir, &mut files);
    for f in files {
        let Ok(text) = std::fs::read_to_string(&f) else {
            continue;
        };
        for chunk in text.split(".route(").skip(1) {
            let Some(path) = extract_route_path(chunk) else {
                continue;
            };
            if !path.starts_with("/api") || !chunk.contains("post(") {
                continue;
            }
            scanned += 1;
            let hit = path.split('/').any(|seg| {
                SENSITIVE_KEYWORDS
                    .iter()
                    .any(|k| seg.to_lowercase().starts_with(k))
            });
            if !hit {
                continue;
            }
            let gated = GATED_ROUTES
                .iter()
                .any(|(_, pat)| pat_match(pat, path.trim_end_matches('/')));
            let exempt = GUARD_EXEMPT
                .iter()
                .any(|e| pat_match(e, path.trim_end_matches('/')));
            if !gated && !exempt {
                unguarded.push(format!("POST {path}（{}）", f.display()));
            }
        }
    }
    GuardVerdict {
        scanned_routes: scanned,
        unguarded,
    }
}

/// 从 `.route(` 之后的文本取第一个含 "/api" 的字符串字面量（兼容 format! 宏包装）
fn extract_route_path(chunk: &str) -> Option<String> {
    let mut rest = chunk;
    while let Some(start) = rest.find('"') {
        let after = &rest[start + 1..];
        let end = after.find('"')?;
        let lit = &after[..end];
        if lit.contains("/api") {
            return Some(lit.to_string());
        }
        rest = &after[end + 1..];
    }
    None
}

fn collect_rs(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() {
            collect_rs(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 配对码格式与熵：12 字符 4-4-4 分组，字符都在无易混淆字母表里，PHC 格式哈希
    #[test]
    fn code_format_is_grouped_and_alphabet_only() {
        let (code, phc) = new_code_hash().unwrap();
        assert_eq!(code.replace('-', "").len(), CODE_GROUPS * CODE_GROUP_LEN);
        assert_eq!(code.matches('-').count(), CODE_GROUPS - 1, "{code}");
        assert!(
            code.chars()
                .filter(|c| *c != '-')
                .all(|c| CODE_ALPHABET.contains(&(c as u8))),
            "{code}"
        );
        assert!(phc.starts_with("$argon2"), "应是 PHC 格式：{phc}");
        assert!(verify_code(&phc, &code));
        assert!(!verify_code(&phc, "WRONG-WRONG"));
    }

    /// 持久门全链路：首启生成 → 可校验 → 换码后旧码失效、代数 +1
    #[test]
    fn gate_persistent_reset_flow() {
        let dir = std::env::temp_dir().join(format!("an-hsgate-{}", Uuid::new_v4().simple()));
        let gate = HumanGate::open(Some(&dir)).unwrap();
        let code = gate.take_fresh_code().unwrap();
        assert!(verify_code(
            &read_hash_file(&dir.join(HASH_FILE)).unwrap().1,
            &code
        ));
        gate.reset_code().unwrap();
        let (gen2, phc2) = read_hash_file(&dir.join(HASH_FILE)).unwrap();
        assert_eq!(gen2, 2);
        assert!(!verify_code(&phc2, &code), "旧码应失效");
        let new_code = gate.take_fresh_code().unwrap();
        assert_ne!(new_code, code);
        assert!(verify_code(&phc2, &new_code));
        // 再次打开：读文件，无新码可取
        let reopened = HumanGate::open(Some(&dir)).unwrap();
        assert!(reopened.take_fresh_code().is_none());
        let _ = std::fs::remove_dir_all(dir);
    }

    /// 上闸匹配：模式段、通配段、尾斜杠、方法
    #[test]
    fn gated_matching() {
        assert!(is_gated("POST", "/api/tasks/t-1/approve"));
        assert!(is_gated("POST", "/api/desktop/v1/approvals/a-1/decide/"));
        assert!(is_gated("POST", "/api/world/mcpmes/execute"));
        assert!(is_gated("POST", "/api/world/prod/execute"));
        assert!(!is_gated("GET", "/api/tasks/t-1"));
        assert!(!is_gated("POST", "/api/tasks/t-1/cancel"));
        assert!(!is_gated("POST", "/api/conversations"));
        assert!(!is_gated("POST", LOGIN_PATH));
    }
}
