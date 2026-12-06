//! RT-FB-01：反馈接口校验 message_id 存在性（#823，审计 B-06）。
//! 不存在的 message_id 被拒且不写库；存在的照常写入。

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

async fn boot() -> (String, Arc<Runtime>) {
    let rt = Arc::new(
        Runtime::new(
            AppConfig::parse(
                r#"[llm]
base_url = "http://127.0.0.1:9/v1"
model = "m"
max_retries = 0
[agents.general]
enabled = false
[agents.coding]
enabled = false
"#,
            )
            .unwrap()
            .0,
            Store::open(std::path::Path::new(":memory:")).unwrap(),
        )
        .unwrap(),
    );
    let base = serve(an_server::api(rt.clone())).await;
    (base, rt)
}

async fn post_feedback(base: &str, message_id: &str) -> (u16, Value) {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(5))
        .build()
        .unwrap();
    let r = client
        .post(format!("{base}/api/feedback"))
        .json(&json!({
            "message_id": message_id,
            "original_action": "respond",
            "correct_action": "delegate",
            "note": "应该委派给后台"
        }))
        .send()
        .await
        .unwrap();
    (r.status().as_u16(), r.json().await.unwrap_or(Value::Null))
}

/// 用消息正文查（similar_feedback 按消息内容 dice 匹配，且内联 JOIN 消息表——
/// 指向不存在消息的行天然不可见）：能取到即说明反馈已落库且消息引用有效
fn feedback_rows(rt: &Runtime, message_content: &str) -> usize {
    rt.store
        .similar_feedback(message_content, 10)
        .unwrap()
        .len()
}

#[tokio::test]
async fn rt_fb_01_feedback_rejects_missing_message_and_accepts_existing() {
    let (base, rt) = boot().await;
    rt.store.create_conversation("t").unwrap();
    rt.store
        .add_message(
            &rt.store.list_conversations().unwrap().remove(0).id,
            "assistant",
            "回答",
            None,
        )
        .unwrap();
    let existing = rt
        .store
        .list_messages(&rt.store.list_conversations().unwrap().remove(0).id, None)
        .unwrap()
        .remove(0)
        .id;

    // ① 不存在的 message_id：当前实现照写不误（Red）→ 期望 404 且不写库
    let (s, v) = post_feedback(&base, "msg-不存在").await;
    assert_eq!(s, 404, "不存在的 message_id 应 404：{s} {v}");
    assert_eq!(feedback_rows(&rt, "回答"), 0, "被拒的反馈不得写库");

    // ② 存在的 message_id：照常写入（回归）
    let (s, v) = post_feedback(&base, &existing).await;
    assert_eq!(s, 200, "存在的 message_id 应照常写入：{s} {v}");
    assert_eq!(feedback_rows(&rt, "回答"), 1, "合法反馈应落库");
}
