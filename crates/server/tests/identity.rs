//! RT-IDEN：服务端身份层地基（#397 P2/S1，契约 identity-and-approval A7 上半 + B4）。
//! 用例定义见 docs/testing/CASES.md「服务端身份层」。
//!
//! 口径（2026-12-03 用户批准的身份实施方案 S1）：
//! - 夹具头 `x-desktop-principal` 仅在 `desktop.test_fixtures = true`（显式测试模式）时生效；
//! - 生产模式（false）**不采信**夹具头：请求按本机默认身份（local）处理，
//!   行为必须与「不带夹具头的同一请求」完全一致（含状态码与响应体）；
//! - 既有夹具隔离口径不变：测试模式下逐头解析、无头回退，与历史行为兼容。
//!
//! 选「不采信」而非 403 的原因：桌面 UI 在正常模式下也会随请求发送该头
//! （web/src/desktop/principalStore.ts），硬 403 会打断正常使用；不采信同样
//! 使生产身份不受客户端控制，且夹具证据授权本就同时播给 local。

use std::sync::Arc;
use std::time::Duration;

use an_runtime::config::AppConfig;
use an_runtime::store::Store;
use an_runtime::Runtime;
use serde_json::Value;

async fn serve(app: axum::Router) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    format!("http://{addr}")
}

fn config(test_fixtures: bool) -> AppConfig {
    toml::from_str(&format!(
        "[llm]\nbase_url = \"http://127.0.0.1:9/v1\"\nmodel = \"m\"\nmax_retries = 0\n\
         [agents.general]\nenabled = false\n[agents.coding]\nenabled = false\n\
         [desktop]\ntest_fixtures = {test_fixtures}\n"
    ))
    .unwrap()
}

struct Api {
    base: String,
    http: reqwest::Client,
}

impl Api {
    /// `principal = None` 表示不带夹具头（本机默认身份口径）。
    async fn get(&self, path: &str, principal: Option<&str>) -> (u16, Value) {
        let mut r = self.http.get(format!("{}{path}", self.base));
        if let Some(p) = principal {
            r = r.header("x-desktop-principal", p);
        }
        let resp = r.send().await.unwrap();
        (
            resp.status().as_u16(),
            resp.json().await.unwrap_or(Value::Null),
        )
    }
}

async fn boot(test_fixtures: bool) -> (Api, Arc<Runtime>, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(an_core::new_id("an-iden"));
    std::fs::create_dir_all(&dir).unwrap();
    let db_path = dir.join("an.db");
    let rt = Arc::new(Runtime::new(config(test_fixtures), Store::open(&db_path).unwrap()).unwrap());
    let api = Api {
        base: serve(an_server::api(rt.clone())).await,
        http: reqwest::Client::builder()
            .timeout(Duration::from_secs(10))
            .build()
            .unwrap(),
    };
    (api, rt, db_path)
}

/// RT-IDEN-01（基线补录 + 夹具/真人解析）：测试模式（test_fixtures=true）下，
/// 夹具头逐头解析（alice/bob 各自生效），无头按本机默认身份回退——与历史行为一致。
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rt_iden_01_fixture_header_parsed_only_in_test_mode() {
    let (api, _, _) = boot(true).await;

    // 夹具头生效：alice 有授权（夹具授权播给 alice/carol/local）→ 200；bob 无授权 → 403
    let (s_alice, v_alice) = api
        .get(
            "/api/desktop/v1/evidence/ev-smt-qc-1?view=summary",
            Some("alice"),
        )
        .await;
    assert_eq!(s_alice, 200, "{v_alice}");
    assert_eq!(v_alice["principal"], "alice");
    let (s_bob, v_bob) = api
        .get(
            "/api/desktop/v1/evidence/ev-smt-qc-1?view=summary",
            Some("bob"),
        )
        .await;
    assert_eq!(s_bob, 403, "夹具身份 bob 应按其自身授权判定：{v_bob}");
    assert_eq!(v_bob["code"], "forbidden");

    // 无头 = 本机默认身份（local，有授权）→ 与 alice 同样可见该证据
    let (s_local, v_local) = api
        .get("/api/desktop/v1/evidence/ev-smt-qc-1?view=summary", None)
        .await;
    assert_eq!(s_local, 200, "{v_local}");

    // 列表端点：夹具头决定可见集合——bob 无授权 → 空列表；alice 有授权 → 非空
    let (_, v_bob_list) = api
        .get("/api/desktop/v1/tasks/TASK-2026-018/evidence", Some("bob"))
        .await;
    assert_eq!(v_bob_list["principal"], "bob");
    let bob_items = v_bob_list["evidence"].as_array().unwrap();
    assert!(
        bob_items.is_empty(),
        "bob 不应看到未授权证据：{bob_items:?}"
    );
    let (_, v_alice_list) = api
        .get(
            "/api/desktop/v1/tasks/TASK-2026-018/evidence",
            Some("alice"),
        )
        .await;
    assert_eq!(v_alice_list["principal"], "alice");
    assert!(
        !v_alice_list["evidence"].as_array().unwrap().is_empty(),
        "alice 应看到已授权证据"
    );
}

/// RT-IDEN-02（新行为，Red→Green）：生产模式（test_fixtures=false）不采信夹具头——
/// 任何夹具头请求的响应与「同一请求不带夹具头」完全一致（身份不受客户端控制）。
/// Red 基线：夹具头被无条件采信，bob 头会得到与无头不同的（403/空列表）响应。
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rt_iden_02_production_mode_ignores_fixture_header() {
    let (api, _, _) = boot(false).await;

    // 详情端点：bob 头 vs 无头——生产模式必须逐字节同判（local 身份 → 200）
    let (s_headless, v_headless) = api
        .get("/api/desktop/v1/evidence/ev-smt-qc-1?view=summary", None)
        .await;
    let (s_bob, v_bob) = api
        .get(
            "/api/desktop/v1/evidence/ev-smt-qc-1?view=summary",
            Some("bob"),
        )
        .await;
    assert_eq!(
        (s_bob, &v_bob),
        (s_headless, &v_headless),
        "生产模式带夹具头 bob 与不带头的响应必须一致（不采信夹具头）"
    );
    let (s_alice, v_alice) = api
        .get(
            "/api/desktop/v1/evidence/ev-smt-qc-1?view=summary",
            Some("alice"),
        )
        .await;
    assert_eq!(
        (s_alice, &v_alice),
        (s_headless, &v_headless),
        "生产模式带夹具头 alice 与不带头的响应必须一致"
    );

    // 列表端点：同判——bob 头不得缩小可见集合，也不得回显 bob 身份
    let (_, v_list_headless) = api
        .get("/api/desktop/v1/tasks/TASK-2026-018/evidence", None)
        .await;
    let (_, v_list_bob) = api
        .get("/api/desktop/v1/tasks/TASK-2026-018/evidence", Some("bob"))
        .await;
    assert_eq!(
        v_list_bob, v_list_headless,
        "生产模式列表端点同样不采信夹具头"
    );
    assert_ne!(
        v_list_bob["principal"], "bob",
        "生产模式不得把客户端夹具头当作身份回显"
    );
}

/// RT-IDEN-03（#658，新行为 Red→Green）：正式配置（fixtures=false）、无身份头时，
/// 证据列表/详情按本机默认身份（local）做授权——能看到授权给 local 的证据。
/// 场景模拟 #656 清掉 alice 种子授权后的真实环境：alice 对该证据无授权。
/// Red 基线：ACL 端点的 legacy 兼容投影把无头请求按 alice 判断 → local 的证据不可见。
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rt_iden_03_formal_mode_headerless_sees_local_granted_evidence() {
    let (api, _rt, db_path) = boot(false).await;
    // 生产形态证据：任务管线创建、授权仅 local（#596 起正式模式无种子证据，直接落库模拟）
    {
        let conn = rusqlite::Connection::open(&db_path).unwrap();
        conn.execute(
            "INSERT INTO desktop_evidence (id, task_id, title, object_label, collected_at, source_type, version, status, summary, source_body, error_message)
             VALUES ('ev-real-1', 'TASK-REAL', '真实批次检验', '质量批次 REAL-01', '2026-12-04T10:00:00+08:00', '质检系统', 'v1', 'ok', '真实证据摘要', '真实原文', '')",
            [],
        ).unwrap();
        conn.execute(
            "INSERT INTO desktop_evidence_grants (evidence_id, principal_id, revoked_at) VALUES ('ev-real-1', 'local', NULL)",
            [],
        ).unwrap();
    }

    // 无头（正式环境 local 身份）应看到 local 授权的证据
    let (s_detail, v_detail) = api
        .get("/api/desktop/v1/evidence/ev-real-1?view=summary", None)
        .await;
    assert_eq!(
        s_detail, 200,
        "无头按 local 判断应看到 local 授权的证据：{v_detail}"
    );
    let (_, v_list) = api
        .get("/api/desktop/v1/tasks/TASK-REAL/evidence", None)
        .await;
    let ids: Vec<&str> = v_list["evidence"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|e| e["id"].as_str())
        .collect();
    assert!(
        ids.contains(&"ev-real-1"),
        "正式环境无头列表应含 local 授权的证据：{ids:?}"
    );
}
