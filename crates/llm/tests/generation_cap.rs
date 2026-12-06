//! RT-LLMCAP-01：前台生成总时长封顶（#735）。慢速吐 token 的假后端（每 100ms 一段、永不结束）
//! 不能让前台调用一直拖下去：在上限内返回既有 E_LLM_TIMEOUT（TimeoutTotal）。

use std::sync::Arc;
use std::time::{Duration, Instant};

use an_core::codes;
use an_llm::{
    Backend, BackendConfig, ChatMessage, LlmClient, LlmConfig, LlmError, Priority, Timeouts,
};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::Router;

fn msgs() -> Vec<ChatMessage> {
    vec![ChatMessage::system("系统"), ChatMessage::user("你好")]
}

async fn start_dribble() -> String {
    let app = Router::new().route(
        "/v1/chat/completions",
        post(move || {
            // 每 100ms 吐一小段、永不发 [DONE]：模拟 soak 里写满 max_tokens 才停的慢速生成
            let stream = futures::stream::unfold(0u64, |i| async move {
                tokio::time::sleep(Duration::from_millis(100)).await;
                let chunk =
                    format!("data: {{\"choices\":[{{\"delta\":{{\"content\":\"字{i}\"}}}}]}}\n\n");
                Some((Ok::<_, std::io::Error>(chunk.into_bytes()), i + 1))
            });
            async move {
                Response::builder()
                    .header("content-type", "text/event-stream")
                    .body(axum::body::Body::from_stream(stream))
                    .unwrap()
                    .into_response()
            }
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    format!("http://{addr}/v1")
}

fn interactive_client(url: &str, generation: Duration) -> LlmClient {
    let backend = Arc::new(Backend::new(
        "test",
        BackendConfig {
            base_url: url.into(),
            ..BackendConfig::default()
        },
    ));
    let mut t = Timeouts::defaults(300, Priority::Interactive);
    t.generation = Some(generation);
    LlmClient::new(LlmConfig {
        base_url: url.into(),
        ..LlmConfig::default()
    })
    .unwrap()
    .with_backend(backend, "conversation", Priority::Interactive)
    .with_timeouts(t)
}

/// RT-LLMCAP-01：慢速吐 token 在生成上限内被掐断，返回既有 E_LLM_TIMEOUT
#[tokio::test]
async fn rt_llmcap_01_dribbling_generation_is_capped() {
    let url = start_dribble().await;
    let c = interactive_client(&url, Duration::from_secs(2));
    let started = Instant::now();
    // 假后端永远不停：调用必须在生成上限（2s）附近结束，而不是挂死
    let result = tokio::time::timeout(Duration::from_secs(8), c.chat(&msgs())).await;
    let elapsed = started.elapsed();
    let Err(call_err) = result.expect("调用应在 8 秒守护内结束（当前实现会挂死）")
    else {
        panic!("慢速吐 token 应被封顶返回错误，而不是一直成功（耗时 {elapsed:?}）");
    };
    assert!(
        elapsed < Duration::from_secs(5),
        "应在上限附近返回，实际 {elapsed:?}"
    );
    let llm_err = call_err
        .downcast_ref::<LlmError>()
        .unwrap_or_else(|| panic!("应是 LlmError：{call_err:#}"));
    assert_eq!(
        llm_err.kind.code(),
        codes::LLM_TIMEOUT,
        "应走既有 E_LLM_TIMEOUT 路径：{:?}",
        llm_err.kind
    );
}
