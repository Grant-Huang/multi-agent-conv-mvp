//! RT-LLMCAP-02：决策类结构化调用（turn_decision）的输出 token 上限（#735）。
//! 默认 768（schema 字段有界，正常输出几十～几百 token）；配置 `[llm] decision_max_tokens` 可覆盖。
//! soak 证据：turn_decision 曾 6 次写满 4096 token 空转 204–301 秒（#727 ②）。

use std::sync::{Arc, Mutex};

use an_runtime::config::AppConfig;
use an_runtime::store::Store;
use an_runtime::Runtime;
use axum::response::IntoResponse;
use axum::routing::post;
use axum::Json;
use serde_json::{json, Value};

/// 假模型：记录每个请求体，turn_decision / 回答生成均返回脚本内容
struct MockLlm {
    base: String,
    requests: Arc<Mutex<Vec<Value>>>,
}

impl MockLlm {
    async fn start() -> Self {
        let requests: Arc<Mutex<Vec<Value>>> = Arc::default();
        let log = requests.clone();
        let app = axum::Router::new().route(
            "/v1/chat/completions",
            post(move |Json(req): Json<Value>| {
                let log = log.clone();
                async move {
                    let schema = req["response_format"]["json_schema"]["name"]
                        .as_str()
                        .unwrap_or("")
                        .to_string();
                    log.lock().unwrap().push(req.clone());
                    let content = match schema.as_str() {
                        "turn_decision" => json!({
                            "action": "respond", "question": "", "task_goal": "",
                            "task_id": "", "follow_up_kind": "", "change": ""
                        })
                        .to_string(),
                        _ => "好的。".to_string(),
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
            base: format!("http://{addr}/v1"),
            requests,
        }
    }

    /// 某 schema 的第一个请求体
    fn first_call(&self, schema: &str) -> Value {
        self.requests
            .lock()
            .unwrap()
            .iter()
            .find(|r| r["response_format"]["json_schema"]["name"].as_str() == Some(schema))
            .cloned()
            .unwrap_or(Value::Null)
    }
}

fn runtime(base: &str, extra_llm: &str) -> Runtime {
    let dir = std::env::temp_dir().join(an_core::new_id("llmcap"));
    let text = format!(
        r#"
[llm]
base_url = "{base}"
model = "scripted"
max_retries = 0
timeout_secs = 5
{extra_llm}
[backends.local]
kind = "openai"
base_url = "{base}"
[routing]
conversation = "local"
router = "local"
general = "local"
reviewer = "local"
[agents.general]
workspace_dir = "{dir}"
[agents.coding]
enabled = false
[acp]
auto_detect = false
"#,
        base = base,
        extra_llm = extra_llm,
        dir = dir.join("files").display()
    );
    let (config, unknown) = AppConfig::parse(&text).unwrap();
    assert!(unknown.is_empty(), "未知配置键：{unknown:?}");
    Runtime::new(
        config,
        Store::open(std::path::Path::new(":memory:")).unwrap(),
    )
    .unwrap()
}

/// RT-LLMCAP-02：决策类调用的 max_tokens 默认 768、可配置覆盖
#[tokio::test]
async fn rt_llmcap_02_decision_calls_carry_bounded_max_tokens() {
    // ① 默认配置：turn_decision 请求应带 max_tokens = 768
    let mock = MockLlm::start().await;
    let rt = runtime(&mock.base, "");
    rt.store.create_conversation("t").unwrap();
    let conv = rt.store.list_conversations().unwrap().remove(0).id;
    rt.conversation.handle_message(&conv, "在吗").await.unwrap();
    let req = mock.first_call("turn_decision");
    assert!(
        req["max_tokens"] == json!(768),
        "turn_decision 应带默认输出上限 768：{}",
        req["max_tokens"]
    );

    // ② 配置覆盖：decision_max_tokens = 256
    let mock2 = MockLlm::start().await;
    let rt2 = runtime(&mock2.base, "decision_max_tokens = 256\n");
    rt2.store.create_conversation("t").unwrap();
    let conv2 = rt2.store.list_conversations().unwrap().remove(0).id;
    rt2.conversation
        .handle_message(&conv2, "在吗")
        .await
        .unwrap();
    let req2 = mock2.first_call("turn_decision");
    assert!(
        req2["max_tokens"] == json!(256),
        "配置覆盖应生效：{}",
        req2["max_tokens"]
    );
}
