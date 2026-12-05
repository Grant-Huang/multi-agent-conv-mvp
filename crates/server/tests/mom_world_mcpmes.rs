//! World Adapter S1-a 合同：RT-WAMCPMES-01～07（#684；docs/testing/cases/RT-WAMCPMES-*.yaml）。
//! 服务层 `/api/world/mcpmes`；不改 engine / store。
//!
//! 测试内实现一个假 MOM-MCP 读端（rmcp server 角色，内存 duplex 直连，走真实 MCP 协议），
//! 回包形状对照 MOM-MCP 锚点 `ee5834cf` 的网关契约：`get_run` → run 元数据信封、
//! `call_tool(name=get_work_order/list_work_orders)` → `{"ok":true,…}` 业务信封或
//! `{"ok":false,"code":…,"field":…}` 拒绝。写调用由 MOM-MCP S1-b 守卫（本假端同样拒绝，
//! 供 P4 复用）。每个等待都有超时，来源卡住时测试失败而不是挂起。

use an_server::mom_world_mcpmes::{router, McpMesLink, WorldMcpMesState};
use rmcp::{
    model::{
        CallToolRequestParams, CallToolResponse, CallToolResult, Implementation, ListToolsResult,
        PaginatedRequestParams, ServerCapabilities, ServerConfig, Tool,
    },
    service::RequestContext,
    ErrorData as McpError, RoleServer, ServerHandler, ServiceExt,
};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
    time::Duration,
};

const API: &str = "/api/world/mcpmes";
const WAIT: Duration = Duration::from_secs(10);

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

// ---------------------------------------------------------------------------
// 假 MOM-MCP 读端（内存 duplex；回包形状对照 MOM-MCP ee5834cf 网关契约）
// ---------------------------------------------------------------------------

/// 假端的业务行为开关（07 用例的故障/错配注入）。
#[derive(Clone, Copy, PartialEq)]
enum FakeMode {
    Normal,
    /// get_work_order 返回来源内不可见拒绝（WORK_ORDER_NOT_FOUND）。
    OrderNotFound,
    /// get_work_order 返回缺 ok 信封的载荷（响应错配）。
    Mismatch,
}

#[derive(Default)]
struct FakeWorld {
    calls: Vec<String>,
    orders: BTreeMap<String, String>,
}

struct FakeMomMcp {
    world: Arc<Mutex<FakeWorld>>,
    mode: Arc<Mutex<FakeMode>>,
    run: Value,
}

impl FakeMomMcp {
    async fn start(
        mode: FakeMode,
    ) -> (Arc<McpMesLink>, Arc<Mutex<FakeWorld>>, Arc<Mutex<FakeMode>>) {
        let world = Arc::new(Mutex::new(FakeWorld {
            calls: Vec::new(),
            orders: BTreeMap::from([
                ("WO-1".to_string(), "running".to_string()),
                ("WO-2".to_string(), "planned".to_string()),
            ]),
        }));
        let mode = Arc::new(Mutex::new(mode));
        let server = Self {
            world: world.clone(),
            mode: mode.clone(),
            run: json!({
                "ok": true,
                "run_id": "run-1",
                "scenario_id": "cnc",
                "version": 2,
                "closed": false,
                "clock": 42,
                "event_cursor": 7,
                "cursor": 3,
            }),
        };
        let (a, b) = tokio::io::duplex(64 * 1024);
        let (client_read, client_write) = tokio::io::split(a);
        let (server_read, server_write) = tokio::io::split(b);
        tokio::spawn(async move {
            // serve() 完成握手即返回；持住 RunningService 并 waiting() 持续服务，
            // 否则服务随握手结束立即关停（broken pipe）。
            match server.serve((server_read, server_write)).await {
                Ok(service) => {
                    let _ = service.waiting().await;
                }
                Err(e) => eprintln!("fake mom-mcp server failed: {e}"),
            }
        });
        let link = tokio::time::timeout(WAIT, McpMesLink::connect(client_read, client_write))
            .await
            .expect("link handshake timed out")
            .expect("link handshake must succeed");
        (link, world, mode)
    }
}

impl ServerHandler for FakeMomMcp {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("mom-mcp-fake", "test"))
    }

    async fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, McpError> {
        Ok(ListToolsResult::with_all_items(vec![
            Tool::new(
                "get_run",
                "Read run metadata",
                json!({"type":"object","properties":{"run_id":{"type":"string"}},"required":["run_id"]})
                    .as_object()
                    .cloned()
                    .unwrap(),
            ),
            Tool::new(
                "read_events",
                "Read already delivered events",
                json!({"type":"object","properties":{"run_id":{"type":"string"}},"required":["run_id"]})
                    .as_object()
                    .cloned()
                    .unwrap(),
            ),
            Tool::new(
                "call_tool",
                "Call a business tool within this run",
                json!({"type":"object","properties":{"run_id":{"type":"string"},"name":{"type":"string"},"arguments":{"type":"object"}},"required":["run_id","name","arguments"]})
                    .as_object()
                    .cloned()
                    .unwrap(),
            ),
        ]))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, McpError> {
        let name = request.name.to_string();
        let args = Value::Object(request.arguments.unwrap_or_default());
        {
            let mut world = self.world.lock().unwrap();
            world.calls.push(format!("{name} {}", args));
        }
        let value = match name.as_str() {
            "get_run" => self.run.clone(),
            "call_tool" => {
                let business = args["name"].as_str().unwrap_or("");
                let mode = *self.mode.lock().unwrap();
                match business {
                    "get_work_order" => {
                        let id = args["arguments"]["work_order"].as_str().unwrap_or("");
                        let status = self.world.lock().unwrap().orders.get(id).cloned();
                        match (mode, status) {
                            (FakeMode::Mismatch, _) => json!({"payload": "garbage"}),
                            (_, None) => {
                                json!({"ok":false,"code":"WORK_ORDER_NOT_FOUND","field":"work_order"})
                            }
                            (_, Some(status)) => json!({
                                "ok": true,
                                "run_id": args["run_id"],
                                "work_order": id,
                                "status": status,
                            }),
                        }
                    }
                    "list_work_orders" => {
                        let world = self.world.lock().unwrap();
                        let orders: Vec<Value> = world
                            .orders
                            .iter()
                            .map(|(id, status)| json!({"work_order": id, "status": status}))
                            .collect();
                        json!({
                            "ok": true,
                            "run_id": args["run_id"],
                            "orders": orders,
                            "next_after_work_order": Value::Null,
                        })
                    }
                    // S1-b 守卫：读端写调用被拒（P4 宿主侧工具面收敛与此共同验证）。
                    _ => json!({"ok":false,"code":"ACCESS_DENIED","field":"name"}),
                }
            }
            _ => json!({"ok":false,"code":"UNKNOWN_TOOL","field":"name"}),
        };
        Ok(CallToolResult::structured(value).into())
    }
}

async fn post_json(client: &reqwest::Client, url: &str, path: &str, body: Value) -> (u16, Value) {
    let resp = client
        .post(format!("{url}{API}{path}"))
        .json(&body)
        .send()
        .await
        .unwrap();
    let status = resp.status().as_u16();
    let json = resp.json::<Value>().await.unwrap_or(Value::Null);
    (status, json)
}

fn server_with_link(link: Arc<McpMesLink>) -> axum::Router {
    router(WorldMcpMesState::with_link(link))
}

/// RT-WAMCPMES-03：绑定 run 后 Observe selection=run——模式标识、run 投影与空游标语义。
#[tokio::test]
async fn rt_wamcpmes_03_observe_run_snapshot_carries_mode_marker_and_empty_cursor() {
    let (link, _world, _mode) = FakeMomMcp::start(FakeMode::Normal).await;
    let (url, _task) = spawn_router(server_with_link(link)).await;
    let client = reqwest::Client::new();
    let (status, bound) = post_json(
        &client,
        &url,
        "/bind",
        json!({"request_id": "rt-03", "run_id": "run-1"}),
    )
    .await;
    assert_eq!(status, 200, "bind 应成功：{bound}");
    assert_eq!(bound["run_id"], "run-1");
    let world_id = bound["world_id"].as_str().unwrap().to_string();
    let (status, observe) = post_json(
        &client,
        &url,
        "/observe",
        json!({"request_id": "rt-03", "world_id": world_id, "selection": {"type": "run"}}),
    )
    .await;
    assert_eq!(status, 200, "{observe}");
    assert_eq!(observe["protocol_version"], 1);
    assert_eq!(observe["mode"], "des_dynamic", "模式标识可见（CH-P8）");
    assert_eq!(
        observe["provenance"], "mcpmes",
        "模拟标识，非 production/fixture"
    );
    assert_eq!(observe["as_of"], "sim:42");
    let object = &observe["objects"][0];
    assert_eq!(object["ref"], json!({"type": "run", "id": "run-1"}));
    assert_eq!(object["state"]["scenario_id"], "cnc");
    assert_eq!(object["state"]["version"], 2);
    assert_eq!(object["state"]["closed"], false);
    assert_eq!(object["state"]["clock"], 42);
    assert_eq!(object["state"]["event_cursor"], 7);
    // 空游标语义（§7.1）：无订阅流时快照不携带续读游标。
    assert_eq!(observe["cursor"], Value::Null);
    assert_eq!(observe["publish_seq"], Value::Null);
    assert_eq!(observe["events"], json!([]));
    assert_eq!(observe["consistency"], "per_source");
}

/// RT-WAMCPMES-04：Observe selection=work_order——§7.1 只读切片与 object_version 省略。
#[tokio::test]
async fn rt_wamcpmes_04_observe_work_order_carries_d55_slice() {
    let (link, _world, _mode) = FakeMomMcp::start(FakeMode::Normal).await;
    let (url, _task) = spawn_router(server_with_link(link)).await;
    let client = reqwest::Client::new();
    let (_, bound) = post_json(&client, &url, "/bind", json!({"run_id": "run-1"})).await;
    let world_id = bound["world_id"].as_str().unwrap().to_string();
    let (status, observe) = post_json(
        &client,
        &url,
        "/observe",
        json!({"world_id": world_id, "selection": {"type": "work_order", "id": "WO-1"}}),
    )
    .await;
    assert_eq!(status, 200, "{observe}");
    let object = &observe["objects"][0];
    assert_eq!(object["ref"], json!({"type": "work_order", "id": "WO-1"}));
    assert_eq!(object["source"], "mcpmes");
    let state = &object["state"];
    assert_eq!(
        state["display_number"], "WO-1",
        "Mock MES 无独立显示号，取工单 id"
    );
    assert_eq!(state["source_status"], "running", "Mock MES 原始状态");
    assert_eq!(
        state["normalized_status"],
        Value::Null,
        "本体归一状态未发布"
    );
    assert_eq!(state["mapping_version"], "mock-0.1");
    assert_eq!(state["mapping_issue"], "unmapped");
    assert!(
        object.get("object_version").is_none(),
        "来源无可靠版本时省略 object_version，不得伪造"
    );
    assert_eq!(observe["provenance"], "mcpmes");
    assert_eq!(observe["as_of"], "sim:42");
    assert_eq!(observe["cursor"], Value::Null);
}

/// RT-WAMCPMES-05：Observe selection=work_orders——列表投影与空游标。
#[tokio::test]
async fn rt_wamcpmes_05_observe_work_orders_lists_projection() {
    let (link, _world, _mode) = FakeMomMcp::start(FakeMode::Normal).await;
    let (url, _task) = spawn_router(server_with_link(link)).await;
    let client = reqwest::Client::new();
    let (_, bound) = post_json(&client, &url, "/bind", json!({"run_id": "run-1"})).await;
    let world_id = bound["world_id"].as_str().unwrap().to_string();
    let (status, observe) = post_json(
        &client,
        &url,
        "/observe",
        json!({"world_id": world_id, "selection": {"type": "work_orders"}}),
    )
    .await;
    assert_eq!(status, 200, "{observe}");
    let objects = observe["objects"].as_array().unwrap();
    assert_eq!(objects.len(), 2, "覆盖投影内全部工单");
    for object in objects {
        assert_eq!(object["ref"]["type"], "work_order");
        assert!(object["state"]["display_number"].is_string());
        assert_eq!(object["state"]["normalized_status"], Value::Null);
        assert_eq!(object["state"]["mapping_version"], "mock-0.1");
        assert_eq!(object["source"], "mcpmes");
    }
    assert_eq!(observe["provenance"], "mcpmes");
    assert_eq!(observe["cursor"], Value::Null);
    assert_eq!(observe["publish_seq"], Value::Null);
    assert_eq!(observe["events"], json!([]));
}

/// RT-WAMCPMES-06：绑定与跨引用保护——未绑定世界 404、未绑定 run 400，且来源调用数为零。
#[tokio::test]
async fn rt_wamcpmes_06_binding_guard_rejects_without_source_calls() {
    let (link, world, _mode) = FakeMomMcp::start(FakeMode::Normal).await;
    let (url, _task) = spawn_router(server_with_link(link)).await;
    let client = reqwest::Client::new();
    // 未绑定的 world_id：404 WORLD_NOT_FOUND。
    let (status, err) = post_json(
        &client,
        &url,
        "/observe",
        json!({"world_id": "mcpmes-none", "selection": {"type": "run"}}),
    )
    .await;
    assert_eq!(status, 404, "{err}");
    assert_eq!(err["code"], "WORLD_NOT_FOUND");
    // 绑定未指定 run：Observe 工单需先绑定 run，400 INVALID_ARGUMENT。
    let (_, bound) = post_json(&client, &url, "/bind", json!({})).await;
    let world_id = bound["world_id"].as_str().unwrap().to_string();
    let (status, err) = post_json(
        &client,
        &url,
        "/observe",
        json!({"world_id": world_id, "selection": {"type": "work_order", "id": "WO-1"}}),
    )
    .await;
    assert_eq!(status, 400, "{err}");
    assert_eq!(err["code"], "INVALID_ARGUMENT");
    // 两种拒绝均不产生对 MOM-MCP 的来源调用。
    assert!(
        world.lock().unwrap().calls.is_empty(),
        "绑定守卫应在来源调用前拒绝"
    );
}

/// RT-WAMCPMES-07：§4.3 契约用例对模拟世界——来源故障 503、不可见 404、错配 502。
#[tokio::test]
async fn rt_wamcpmes_07_source_failures_map_to_contract_codes() {
    let client = reqwest::Client::new();
    // (a) 来源进程拉起失败：503 SOURCE_UNAVAILABLE，调用数为零，不回退模拟数据（MX-10）。
    let (url, _task) = spawn_router(router(WorldMcpMesState::with_config(
        "/nonexistent/mom-mcp-p2-test",
        "/tmp/mom-mcp-p2-test.sqlite",
    )))
    .await;
    let (status, err) = post_json(&client, &url, "/bind", json!({"run_id": "run-1"})).await;
    assert_eq!(status, 503, "来源故障应 503；got {status} {err}");
    assert_eq!(err["code"], "SOURCE_UNAVAILABLE");
    assert!(
        err["message"]
            .as_str()
            .unwrap()
            .contains("/nonexistent/mom-mcp-p2-test"),
        "诊断信息应包含失败命令名"
    );

    // (b) mcpmes_db 未配置：503 WORLD_UNAVAILABLE。
    let (url, _task) = spawn_router(router(WorldMcpMesState::with_command(
        "/nonexistent/mom-mcp-p2-test",
    )))
    .await;
    let (status, err) = post_json(&client, &url, "/bind", json!({"run_id": "run-1"})).await;
    assert_eq!(status, 503, "{err}");
    assert_eq!(err["code"], "WORLD_UNAVAILABLE");

    // (c) 来源内工单不可见：404 ORDER_NOT_VISIBLE（不推断范围外对象是否存在）。
    let (link, _world, _mode) = FakeMomMcp::start(FakeMode::OrderNotFound).await;
    let (url, _task) = spawn_router(server_with_link(link)).await;
    let (_, bound) = post_json(&client, &url, "/bind", json!({"run_id": "run-1"})).await;
    let world_id = bound["world_id"].as_str().unwrap().to_string();
    let (status, err) = post_json(
        &client,
        &url,
        "/observe",
        json!({"world_id": world_id, "selection": {"type": "work_order", "id": "WO-9"}}),
    )
    .await;
    assert_eq!(status, 404, "{err}");
    assert_eq!(err["code"], "ORDER_NOT_VISIBLE");

    // (d) 来源响应错配：502 INVALID_SOURCE_RESPONSE。
    let (link, _world, _mode) = FakeMomMcp::start(FakeMode::Mismatch).await;
    let (url, _task) = spawn_router(server_with_link(link)).await;
    let (_, bound) = post_json(&client, &url, "/bind", json!({"run_id": "run-1"})).await;
    let world_id = bound["world_id"].as_str().unwrap().to_string();
    let (status, err) = post_json(
        &client,
        &url,
        "/observe",
        json!({"world_id": world_id, "selection": {"type": "work_order", "id": "WO-1"}}),
    )
    .await;
    assert_eq!(status, 502, "{err}");
    assert_eq!(err["code"], "INVALID_SOURCE_RESPONSE");
}
