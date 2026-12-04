//! World Adapter S1-a P1 骨架合同：RT-WAMCPMES-01～02（#684；docs/testing/cases/RT-WAMCPMES-*.yaml）。
//! 服务层 `/api/world/mcpmes`；不改 engine / store。

use an_server::mom_world_mcpmes::{router, WorldMcpMesState};
use serde_json::Value;

const API: &str = "/api/world/mcpmes";

async fn spawn_router(app: axum::Router) -> (String, tokio::task::JoinHandle<()>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let task = tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    (url, task)
}

fn server() -> axum::Router {
    router(WorldMcpMesState::with_command("/tmp/mom-mcp"))
}

/// RT-WAMCPMES-01：bind 返回 world_id、模式 `des_dynamic` 与协议版本（模式标识可见，CH-P8）。
#[tokio::test]
async fn rt_wamcpmes_01_bind_returns_des_dynamic_mode() {
    let (url, _task) = spawn_router(server()).await;
    let client = reqwest::Client::new();
    let bound: Value = client
        .post(format!("{url}{API}/bind"))
        .json(&serde_json::json!({ "request_id": "rt-01" }))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(bound["mode"], "des_dynamic");
    assert_eq!(bound["backend"], "mcpmes");
    assert_eq!(bound["protocol_version"], 1);
    assert!(bound["world_id"].as_str().unwrap().starts_with("mcpmes-"));
}

/// RT-WAMCPMES-02：health 报告后端与模式，且不回显命令路径（服务端配置不外泄）。
#[tokio::test]
async fn rt_wamcpmes_02_health_reports_mode_without_command_path() {
    let (url, _task) = spawn_router(server()).await;
    let client = reqwest::Client::new();
    let h: Value = client
        .get(format!("{url}{API}/health"))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(h["ok"], true);
    assert_eq!(h["mode"], "des_dynamic");
    assert_eq!(h["backend"], "mcpmes");
    let body = h.to_string();
    assert!(!body.contains("mom-mcp"), "health 不得回显命令路径");
    assert!(!body.contains("/tmp"), "health 不得回显配置路径");
}
