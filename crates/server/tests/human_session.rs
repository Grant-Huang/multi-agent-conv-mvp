//! RT-IDAPPR-10～14：S4a 人凭证与 agent 隔离（#742，D-93；契约 identity-and-approval B1/B5）。
//! 用例定义见 docs/testing/cases/RT-IDAPPR-*.yaml。
//!
//! 无凭证的本机进程（agent 子进程、被提示注入后的工具调用）不能调用批准类接口；
//! 人在浏览器里用配对码换取 HttpOnly 会话 cookie 才能批准。

use std::sync::Arc;
use std::time::Duration;

use an_runtime::config::AppConfig;
use an_runtime::store::Store;
use an_runtime::Runtime;
use serde_json::{json, Value};

async fn serve(app: axum::Router) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    format!("http://{addr}")
}

fn config(test_fixtures: bool, db: &std::path::Path) -> AppConfig {
    toml::from_str(&format!(
        "[llm]\nbase_url = \"http://127.0.0.1:9/v1\"\nmodel = \"m\"\nmax_retries = 0\n\
         [agents.general]\nenabled = false\n[agents.coding]\nenabled = false\n\
         [server]\ndb_path = \"{}\"\n\
         [desktop]\ntest_fixtures = {test_fixtures}\n",
        db.display()
    ))
    .unwrap()
}

struct Api {
    base: String,
    http: reqwest::Client,
}

impl Api {
    /// 不带 cookie / Origin 的裸调用（模拟本机 agent 的 HTTP 请求）
    async fn post_bare(&self, path: &str, body: Value) -> (u16, Value) {
        let r = self
            .http
            .post(format!("{}{path}", self.base))
            .json(&body)
            .send()
            .await
            .unwrap();
        (r.status().as_u16(), r.json().await.unwrap_or(Value::Null))
    }
    /// 浏览器同源形态：带 Origin + 会话 cookie；`origin` 覆盖用于 Origin 不符场景
    async fn post_browser(
        &self,
        path: &str,
        body: Value,
        cookie: Option<&str>,
        origin: Option<&str>,
    ) -> (u16, Value) {
        let mut r = self.http.post(format!("{}{path}", self.base)).json(&body);
        if let Some(c) = cookie {
            r = r.header("cookie", c);
        }
        r = r.header("origin", origin.unwrap_or(&self.base));
        let resp = r.send().await.unwrap();
        (
            resp.status().as_u16(),
            resp.json().await.unwrap_or(Value::Null),
        )
    }
    async fn get(&self, path: &str) -> (u16, Value) {
        let r = self
            .http
            .get(format!("{}{path}", self.base))
            .send()
            .await
            .unwrap();
        (r.status().as_u16(), r.json().await.unwrap_or(Value::Null))
    }
    /// 造一张等待批准的审批单（reset 是既有夹具入口；生产模式下准备调用也上闸，须带会话），
    /// 返回 (审批单 id, plan_revision, 任务 id)
    async fn pending_approval(&self, cookie: Option<&str>) -> (String, i64, String) {
        let task = format!("TASK-IDAPPR-{}", an_core::new_id("t"));
        let (s, v) = self
            .post_browser(
                &format!("/api/desktop/v1/tasks/{task}/approvals/reset"),
                json!({}),
                cookie,
                None,
            )
            .await;
        assert_eq!(s, 200, "{v}");
        let appr = v["approval"].clone();
        (
            appr["id"].as_str().unwrap().to_string(),
            appr["plan_revision"].as_i64().unwrap(),
            task,
        )
    }
}

async fn boot(test_fixtures: bool) -> (Api, Arc<an_server::human_session::HumanGate>) {
    let dir = std::env::temp_dir().join(an_core::new_id("an-idappr"));
    std::fs::create_dir_all(&dir).unwrap();
    let db = dir.join("an.db");
    let rt = Arc::new(
        Runtime::new(config(test_fixtures, &db), Store::open(&db).unwrap()).unwrap(),
    );
    let (app, gate) = an_server::api_with_gate(rt.clone());
    (
        Api {
            base: serve(app).await,
            http: reqwest::Client::builder()
                .timeout(Duration::from_secs(10))
                .build()
                .unwrap(),
        },
        gate,
    )
}

async fn approval_status(api: &Api, task: &str) -> Option<String> {
    let (_, v) = api
        .get(&format!("/api/desktop/v1/tasks/{task}/approvals"))
        .await;
    v["approval"]["status"].as_str().map(String::from)
}

/// RT-IDAPPR-10：无 cookie / 无效 cookie / Origin 不符 → 拒绝且状态不变
#[tokio::test]
async fn rt_idappr_10_uncredentialed_calls_rejected_state_unchanged() {
    let (api, gate) = boot(false).await;
    // 准备需要上闸的夹具入口：用合法会话做（准备 ≠ 断言）
    let code = gate.take_fresh_code().unwrap();
    let (_, v) = api
        .post_browser(
            "/api/desktop/v1/human-session",
            json!({"code": code}),
            None,
            None,
        )
        .await;
    let setup_cookie = format!("agentdeck_human={}", v["token"].as_str().unwrap());
    let (id, rev, task) = api.pending_approval(Some(&setup_cookie)).await;
    let path = format!("/api/desktop/v1/approvals/{id}/decide");
    let body = json!({"decision": "approve", "expected_revision": rev});

    // ① 裸调用（无 Origin、无 cookie）：agent 的一条 curl
    let (s, _) = api.post_bare(&path, body.clone()).await;
    assert!(s == 401 || s == 403, "裸调用应被拒，得到 {s}");
    // ② 有 Origin 但无会话 cookie
    let (s, _) = api.post_browser(&path, body.clone(), None, None).await;
    assert_eq!(s, 401, "有 Origin 无 cookie 应 401，得到 {s}");
    // ③ 无效会话 cookie
    let (s, _) = api
        .post_browser(&path, body.clone(), Some("agentdeck_human=deadbeef"), None)
        .await;
    assert_eq!(s, 401, "无效 cookie 应 401，得到 {s}");
    // ④ Origin 不符（另一台"本机服务"的页面发起）
    let (s, _) = api
        .post_browser(&path, body, None, Some("http://localhost:9999"))
        .await;
    assert_eq!(s, 403, "Origin 不符应 403，得到 {s}");

    // 状态不变：审批单仍在等待
    assert_eq!(
        approval_status(&api, &task).await.as_deref(),
        Some("pending"),
        "被拒调用不得改变批准状态"
    );
}

/// RT-IDAPPR-11：配对码登录 → 会话 → 批准成功；重置换码后旧会话失效
#[tokio::test]
async fn rt_idappr_11_pairing_code_grants_session_and_reset_revokes() {
    let (api, gate) = boot(false).await;
    let code = gate
        .take_fresh_code()
        .expect("首次启动应生成配对码（仅可取一次）");
    assert!(code.chars().count() >= 8, "配对码应足够长：{code}");

    // 登录（同源浏览器形态）
    let (s, v) = api
        .post_browser(
            "/api/desktop/v1/human-session",
            json!({"code": code}),
            None,
            None,
        )
        .await;
    assert_eq!(s, 200, "正确配对码应登录成功：{s} {v}");
    let token = v["token"].as_str().unwrap_or("").to_string();
    assert!(!token.is_empty(), "登录应返回会话令牌：{v}");
    let cookie = format!("agentdeck_human={token}");

    // 用会话批准（夹具准备用同一会话）
    let (id, rev, _task) = api.pending_approval(Some(&cookie)).await;
    let (s, v) = api
        .post_browser(
            &format!("/api/desktop/v1/approvals/{id}/decide"),
            json!({"decision": "approve", "expected_revision": rev}),
            Some(&cookie),
            None,
        )
        .await;
    assert_eq!(s, 200, "有效会话应能批准：{s} {v}");

    // 错误配对码登录被拒
    let (s, _) = api
        .post_browser(
            "/api/desktop/v1/human-session",
            json!({"code": "WRONG-CODE"}),
            None,
            None,
        )
        .await;
    assert_eq!(s, 401, "错误配对码应 401");

    // 重置换码：旧会话失效
    gate.reset_code().expect("重置配对码");
    let new_code = gate.take_fresh_code().expect("重置后应有新码");
    let (_, v2) = api
        .post_browser(
            "/api/desktop/v1/human-session",
            json!({"code": new_code}),
            None,
            None,
        )
        .await;
    let setup2 = format!("agentdeck_human={}", v2["token"].as_str().unwrap());
    let (id2, rev2, _t2) = api.pending_approval(Some(&setup2)).await;
    let (s, _) = api
        .post_browser(
            &format!("/api/desktop/v1/approvals/{id2}/decide"),
            json!({"decision": "approve", "expected_revision": rev2}),
            Some(&cookie),
            None,
        )
        .await;
    assert_eq!(s, 401, "换码后旧会话应失效，得到 {s}");
}

/// RT-IDAPPR-13：连续错误配对码触发退避锁定（防本机在线爆破）
#[tokio::test]
async fn rt_idappr_13_login_rate_limited_after_failures() {
    let (api, gate) = boot(false).await;
    let code = gate.take_fresh_code().unwrap();
    for _ in 0..5 {
        let (s, _) = api
            .post_browser(
                "/api/desktop/v1/human-session",
                json!({"code": "WRONG"}),
                None,
                None,
            )
            .await;
        assert_eq!(s, 401);
    }
    // 锁定期内：正确配对码也被拒
    let (s, _) = api
        .post_browser(
            "/api/desktop/v1/human-session",
            json!({"code": code}),
            None,
            None,
        )
        .await;
    assert_eq!(s, 429, "锁定期内正确配对码也应被拒，得到 {s}");
}

/// RT-IDAPPR-14：test_fixtures 显式测试模式放行夹具身份（B4；现有用例断言不改的保障）
#[tokio::test]
async fn rt_idappr_14_fixture_mode_passes_gate() {
    let (api, _gate) = boot(true).await;
    let (id, rev, _task) = api.pending_approval(None).await;
    // 夹具模式：裸调用（无 cookie、无 Origin）也能批准——现有测试形态
    let (s, v) = api
        .post_bare(
            &format!("/api/desktop/v1/approvals/{id}/decide"),
            json!({"decision": "approve", "expected_revision": rev}),
        )
        .await;
    assert_eq!(s, 200, "夹具模式应放行，得到 {v}");
    assert_eq!(v["approval"]["status"], "approved");
}

/// RT-IDAPPR-12：源码里批准类 POST 路由必须全部在上闸清单或有登记的例外（防漏）
#[test]
fn rt_idappr_12_all_sensitive_routes_are_gated() {
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let verdict = an_server::human_session::route_guard_verdict(&src);
    assert!(
        verdict.scanned_routes >= 15,
        "扫描到的 POST 路由数异常（应覆盖全部 server 路由）：{}",
        verdict.scanned_routes
    );
    assert!(
        verdict.unguarded.is_empty(),
        "发现未上闸、也未登记例外的批准类路由：{:?}",
        verdict.unguarded
    );
}
