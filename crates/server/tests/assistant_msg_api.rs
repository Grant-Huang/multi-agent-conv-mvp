//! RT-ASSTMSG-04（#577 第三个 PR）：助理消息接口带出 source / created_at / task_id。

use std::sync::Arc;

use an_runtime::config::AppConfig;
use an_runtime::store::Store;
use an_runtime::Runtime;
use serde_json::Value;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rt_asstmsg_04_api_exposes_new_fields() {
    let cfg: AppConfig = toml::from_str(
        "[llm]\nbase_url = \"http://127.0.0.1:9/v1\"\nmodel = \"m\"\nmax_retries = 0\n\
         [agents.general]\nenabled = false\n[agents.coding]\nenabled = false\n",
    )
    .unwrap();
    let dir = std::env::temp_dir().join(an_core::new_id("asstmsg-api"));
    std::fs::create_dir_all(&dir).unwrap();
    let store = Store::open(&dir.join("an.db")).unwrap();
    store
        .insert_desktop_assistant_message(
            "m-1",
            "ordinary",
            "标题",
            "正文",
            "agent:test",
            Some("task-9"),
        )
        .unwrap();
    let rt = Arc::new(Runtime::new(cfg, store).unwrap());
    let app = an_server::api(rt);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let v: Value = reqwest::get(format!("http://{addr}/api/desktop/v1/assistant/messages"))
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let m = &v["items"][0];
    assert_eq!(m["id"], "m-1", "{v}");
    assert_eq!(m["source"], "agent:test", "{v}");
    assert_eq!(m["task_id"], "task-9", "{v}");
    assert!(
        m["created_at"].as_str().is_some_and(|s| !s.is_empty()),
        "{v}"
    );
    assert_eq!(v["unread_count"], 1, "{v}");
}
