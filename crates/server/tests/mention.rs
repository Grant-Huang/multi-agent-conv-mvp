//! RT-MENTION：会话内 @ 指名专业 Agent（#590 M1，方案 docs/agent-mention-routing.md）。
//! 用例定义见 docs/testing/cases/。
//!
//! 口径（方案 2.2，2026-12-04 用户批准）：
//! - `@<token>` 在回合入口解析（不花模型调用）；命中 → 指名 agent 直接回答并署名；
//! - 不存在 / 歧义 → 回合失败给明确提示与候选列表（HTTP 400 + candidates），
//!   绝不静默回退（CH-P3）；
//! - 指名回合的风险 / 审批闸照走（指名只决定谁回答，不改变怎么被允许）。

use std::sync::atomic::AtomicUsize;
use std::sync::Arc;
use std::time::Duration;

use an_runtime::config::AppConfig;
use an_runtime::store::Store;
use an_runtime::Runtime;
use axum::response::IntoResponse;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::{json, Value};

// ───────────────────────── 假 LLM 服务（精简自 e2e.rs） ─────────────────────────

fn mock_reply(req: &Value, _format_calls: &AtomicUsize) -> String {
    let schema = req["response_format"]["json_schema"]["name"]
        .as_str()
        .unwrap_or("");
    let msgs = req["messages"].as_array().unwrap();
    let last_user = msgs
        .iter()
        .rev()
        .filter(|m| m["role"] == "user")
        .filter_map(|m| m["content"].as_str())
        .find(|c| !c.starts_with("上面的输出不合格"))
        .unwrap_or("")
        .to_string();
    match schema {
        "turn_decision" => {
            let mut d = json!({"action":"","question":"","task_goal":"","task_id":"","follow_up_kind":"","change":""});
            d["action"] = "respond".into();
            d.to_string()
        }
        "route_decision" => json!({"task_class": "L1", "execution_role": "general", "required_tools": [], "risk_level": "low", "reason": "测试路由"}).to_string(),
        _ => format!("已按指名回答：{last_user}"),
    }
}

async fn serve_llm() -> String {
    let format_calls = Arc::new(AtomicUsize::new(0));
    let app = Router::new()
        .route("/v1/chat/completions", post(llm_handler))
        .with_state(format_calls);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    format!("http://{addr}")
}

async fn llm_handler(
    axum::extract::State(fc): axum::extract::State<Arc<AtomicUsize>>,
    Json(req): Json<Value>,
) -> Json<Value> {
    Json(json!({"choices":[{"message":{"content": mock_reply(&req, &fc)}}]}))
}

async fn serve(app: Router) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    format!("http://{addr}")
}

struct Api {
    base: String,
    http: reqwest::Client,
}

impl Api {
    async fn post_message(&self, conv: &str, text: &str) -> (u16, Value) {
        let resp = self
            .http
            .post(format!("{}/api/conversations/{conv}/messages", self.base))
            .json(&json!({ "text": text }))
            .send()
            .await
            .unwrap();
        (resp.status().as_u16(), resp.json().await.unwrap_or(Value::Null))
    }
    async fn create_conv(&self) -> String {
        let resp = self
            .http
            .post(format!("{}/api/conversations", self.base))
            .json(&json!({}))
            .send()
            .await
            .unwrap();
        let v: Value = resp.json().await.unwrap();
        v["id"].as_str().unwrap().to_string()
    }
}

async fn boot() -> (Api, Arc<Runtime>) {
    let llm = serve_llm().await;
    let dir = std::env::temp_dir().join(an_core::new_id("an-mention"));
    std::fs::create_dir_all(&dir).unwrap();
    let config: AppConfig = toml::from_str(&format!(
        "[llm]\nbase_url = \"{llm}/v1\"\nmodel = \"mock\"\nmax_retries = 1\n\n[agents.general]\nworkspace_dir = \"{}\"\n",
        dir.join("ws").display()
    ))
    .unwrap();
    let rt = Arc::new(
        Runtime::new(config, Store::open(&dir.join("an.db")).unwrap()).unwrap(),
    );
    let api = Api {
        base: serve(an_server::api(rt.clone())).await,
        http: reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .build()
            .unwrap(),
    };
    (api, rt)
}

/// RT-MENTION-02（新行为，Red→Green）：@ 不存在的名字 → 回合失败，
/// HTTP 400 + 明确错误 + 可指名 agent 候选列表；绝不静默回退（CH-P3）。
/// Red 基线：现状 @ 文本直接进判断模型并得到 200。
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rt_mention_02_unknown_name_fails_with_candidates() {
    let (api, rt) = boot().await;
    let conv = api.create_conv().await;
    let (s, v) = api.post_message(&conv, "@不存在的名字 这是什么").await;
    assert_eq!(s, 400, "@ 不存在的名字应 400：{v}");
    assert!(
        !v["error"].as_str().unwrap_or("").is_empty(),
        "应有明确错误说明：{v}"
    );
    let candidates = v["candidates"].as_array().expect("应带候选列表");
    assert!(
        !candidates.is_empty(),
        "候选列表应包含可指名的 agent：{candidates:?}"
    );
    // 候选应来自注册表卡片 id（内置 general 在列）
    let texts: Vec<&str> = candidates.iter().filter_map(|c| c.as_str()).collect();
    assert!(
        texts.iter().any(|t| t.contains("general")),
        "候选应含内置 general：{texts:?}"
    );
    // 注册表卡片（供核对）
    let cards = rt.registry.cards();
    assert!(!cards.is_empty());
}
