//! RT-AMAT（#534 / CH-G1/G5）：回答级「本次参考了」——按回答消息 id 查当时
//! 注入的记忆与资料层、来源、时间（只记元信息不含正文）；撤回后旧回答条目
//! 标 revoked、新回答不再出现；非本人会话 / 不存在一律 404。
//! 用例定义见 docs/testing/cases/RT-AMAT-01～04.yaml。
//! 独立测试二进制以获得专属 MockLlm 端口与夹具（与 history_search 同款）。

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use an_runtime::config::AppConfig;
use an_runtime::store::Store;
use an_runtime::Runtime;
use axum::response::IntoResponse;
use axum::routing::post;
use axum::Json;
use serde_json::{json, Value};

/// 假模型：turn_decision → respond（回答路径）；其余文本请求返回固定回答（SSE）
struct MockLlm {
    base: String,
}

impl MockLlm {
    async fn start() -> Self {
        let app = axum::Router::new().route(
            "/v1/chat/completions",
            post(move |Json(req): Json<Value>| {
                async move {
                    let schema = req["response_format"]["json_schema"]["name"]
                        .as_str()
                        .unwrap_or("")
                        .to_string();
                    let content = if schema == "turn_decision" {
                        json!({"action":"respond","question":"","task_goal":"","task_id":"","follow_up_kind":"","change":""})
                            .to_string()
                    } else {
                        "已参考你的资料完成回答。".to_string()
                    };
                    let chunk =
                        json!({"choices":[{"delta":{"content":content},"finish_reason":"stop"}]});
                    (
                        [(axum::http::header::CONTENT_TYPE, "text/event-stream")],
                        format!("data: {chunk}\n\ndata: [DONE]\n\n"),
                    )
                        .into_response()
                }
            }),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        Self {
            base: format!("http://{addr}"),
        }
    }
}

fn runtime(base: &str) -> Runtime {
    let dir = std::env::temp_dir().join(an_core::new_id("amat"));
    std::fs::create_dir_all(&dir).unwrap();
    let text = format!(
        r#"
[llm]
base_url = "{base}/v1"
model = "scripted"
max_retries = 0
timeout_secs = 5
[backends.local]
kind = "openai"
base_url = "{base}/v1"
[routing]
conversation = "local"
router = "local"
general = "local"
reviewer = "local"
[agents.general]
workspace_dir = "{}"
[agents.coding]
enabled = false
[desktop]
test_fixtures = true
"#,
        dir.join("files").display(),
    );
    let (config, unknown) = AppConfig::parse(&text).unwrap();
    assert!(unknown.is_empty(), "未知配置键：{unknown:?}");
    Runtime::new(config, Store::open(Path::new(":memory:")).unwrap()).unwrap()
}

struct Api {
    base: String,
    http: reqwest::Client,
}

impl Api {
    async fn get_as(&self, path: &str, principal: &str) -> (u16, Value) {
        let r = self
            .http
            .get(format!("{}{path}", self.base))
            .header("x-desktop-principal", principal)
            .send()
            .await
            .unwrap();
        (r.status().as_u16(), r.json().await.unwrap_or(Value::Null))
    }
}

async fn serve_api(rt: Arc<Runtime>) -> Api {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, an_server::api(rt)).await.unwrap() });
    Api {
        base: format!("http://{addr}"),
        http: reqwest::Client::builder()
            .timeout(Duration::from_secs(10))
            .build()
            .unwrap(),
    }
}

/// RT-AMAT-01：带个人记忆的回答 → 按回答 id 查得 L3 层 / 来源 id / 时间；
/// 字段只有元信息，不含记忆正文（CH-G5：引用带时间与出处）
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rt_amat_01_answer_materials_listed_by_answer_id() {
    let llm = MockLlm::start().await;
    let rt = Arc::new(runtime(&llm.base));
    let api = serve_api(rt.clone()).await;
    let conv = rt.store.create_conversation("t").unwrap();
    let mem = rt
        .store
        .create_desktop_memory(
            "local",
            "门禁码记忆",
            "AMAT-01 的门禁码是 7788。",
            "2099-01-01",
            "fact",
        )
        .unwrap();
    let out = rt
        .conversation
        .handle_message(&conv.id, "你好，我的门禁码是多少？")
        .await
        .unwrap();
    let answer_id = out.reply.id;

    let (s, v) = api
        .get_as(
            &format!("/api/desktop/v1/messages/{answer_id}/materials"),
            "local",
        )
        .await;
    assert_eq!(s, 200, "{v}");
    assert_eq!(v["answer_message_id"], json!(answer_id), "{v}");
    assert_eq!(v["conversation_id"], json!(conv.id), "{v}");
    let items = v["materials"].as_array().cloned().unwrap_or_default();
    let hit = items
        .iter()
        .find(|m| m["source_id"] == json!(mem.id))
        .expect("清单应含该条记忆：{v}");
    assert_eq!(hit["layer"], "L3 记忆", "{hit}");
    assert_eq!(hit["status"], "active", "{hit}");
    assert_eq!(hit["title"], "门禁码记忆", "{hit}");
    assert!(
        !hit["at"].as_str().unwrap_or("").is_empty(),
        "应带时间：{hit}"
    );
    let blob = serde_json::to_string(&v).unwrap();
    assert!(!blob.contains("7788"), "清单不得含记忆正文：{blob}");
}

/// RT-AMAT-02：撤回后新一轮回答不再含该记忆；旧回答清单条目保留且 status=revoked
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rt_amat_02_revoked_memory_marked_in_old_absent_in_new() {
    let llm = MockLlm::start().await;
    let rt = Arc::new(runtime(&llm.base));
    let api = serve_api(rt.clone()).await;
    let conv = rt.store.create_conversation("t").unwrap();
    let mem = rt
        .store
        .create_desktop_memory(
            "local",
            "待撤回记忆",
            "AMAT-02 的口径正文。",
            "2099-01-01",
            "fact",
        )
        .unwrap();
    let out1 = rt
        .conversation
        .handle_message(&conv.id, "第一问。")
        .await
        .unwrap();
    rt.store
        .revoke_desktop_memory("local", &mem.id)
        .unwrap()
        .expect("撤回应命中");
    let out2 = rt
        .conversation
        .handle_message(&conv.id, "第二问。")
        .await
        .unwrap();

    let (s, v_new) = api
        .get_as(
            &format!("/api/desktop/v1/messages/{}/materials", out2.reply.id),
            "local",
        )
        .await;
    assert_eq!(s, 200, "{v_new}");
    let new_items = v_new["materials"].as_array().cloned().unwrap_or_default();
    assert!(
        !new_items.iter().any(|m| m["source_id"] == json!(mem.id)),
        "撤回后新一轮回答的清单不得再出现该记忆：{v_new}"
    );

    let (s, v_old) = api
        .get_as(
            &format!("/api/desktop/v1/messages/{}/materials", out1.reply.id),
            "local",
        )
        .await;
    assert_eq!(s, 200, "{v_old}");
    let old_hit = v_old["materials"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .find(|m| m["source_id"] == json!(mem.id))
        .expect("旧回答的历史清单应保留条目（可说明性 CH-G1）");
    assert_eq!(old_hit["status"], "revoked", "{old_hit}");
}

/// RT-AMAT-03：不存在的消息 id / user 消息 id → 一律 404（不泄露存在性）
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rt_amat_03_unknown_or_non_answer_id_404() {
    let llm = MockLlm::start().await;
    let rt = Arc::new(runtime(&llm.base));
    let api = serve_api(rt.clone()).await;
    let conv = rt.store.create_conversation("t").unwrap();
    let user_msg = rt
        .store
        .add_message(&conv.id, "user", "一条用户消息", None)
        .unwrap();

    let (s, _) = api
        .get_as("/api/desktop/v1/messages/msg-not-exist/materials", "local")
        .await;
    assert_eq!(s, 404, "不存在的 id 应 404");
    let (s, _) = api
        .get_as(
            &format!("/api/desktop/v1/messages/{}/materials", user_msg.id),
            "local",
        )
        .await;
    assert_eq!(s, 404, "user 消息不是回答，应 404");
}

/// RT-AMAT-04：非本人会话的回答 → 404（不泄露存在性）；本人 200
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rt_amat_04_cross_principal_answer_materials_404() {
    let llm = MockLlm::start().await;
    let rt = Arc::new(runtime(&llm.base));
    let api = serve_api(rt.clone()).await;
    let conv = rt
        .store
        .create_conversation_for("alice", "alice 会话")
        .unwrap();
    rt.store
        .create_desktop_memory(
            "alice",
            "alice 的记忆",
            "AMAT-04 alice 口径。",
            "2099-01-01",
            "fact",
        )
        .unwrap();
    let out = rt
        .conversation
        .handle_message_as("alice", &conv.id, "alice 的提问")
        .await
        .unwrap();

    let (s, _) = api
        .get_as(
            &format!("/api/desktop/v1/messages/{}/materials", out.reply.id),
            "bob",
        )
        .await;
    assert_eq!(s, 404, "bob 查 alice 的回答资料应 404");
    let (s, v) = api
        .get_as(
            &format!("/api/desktop/v1/messages/{}/materials", out.reply.id),
            "alice",
        )
        .await;
    assert_eq!(s, 200, "alice 查本人回答资料应 200：{v}");
}

/// 防假绿夹具守卫：AMAT-01 的记忆确实被收集（未撤回未过期的 fact 必然命中）——
/// 若记忆没进收集清单，AMAT-01/02 的通过就是假绿。走公开 API 断言。
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn amat_fixture_memory_actually_collected() {
    let llm = MockLlm::start().await;
    let rt = Arc::new(runtime(&llm.base));
    let api = serve_api(rt.clone()).await;
    let conv = rt.store.create_conversation("t").unwrap();
    let mem = rt
        .store
        .create_desktop_memory(
            "local",
            "夹具守卫记忆",
            "AMAT-FIXTURE 的正文。",
            "2099-01-01",
            "fact",
        )
        .unwrap();
    let out = rt
        .conversation
        .handle_message(&conv.id, "提问以触发收集")
        .await
        .unwrap();
    assert!(!out.reply.id.is_empty());
    let (s, v) = api
        .get_as(
            &format!("/api/desktop/v1/messages/{}/materials", out.reply.id),
            "local",
        )
        .await;
    assert_eq!(s, 200, "回答应已留痕：{v}");
    assert!(
        v["materials"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .iter()
            .any(|m| m["source_id"] == json!(mem.id) && m["layer"] == json!("L3 记忆")),
        "夹具记忆应进入回答留痕：{v}"
    );
}
