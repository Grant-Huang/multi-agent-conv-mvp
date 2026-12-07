//! World Adapter S1-a 合同：RT-WAMCPMES-01～11（#684；docs/testing/cases/RT-WAMCPMES-*.yaml）。
//! 服务层 `/api/world/mcpmes`；不改 engine / store（P3 的引擎方法为 an-runtime 新增公共 API，
//! 动作账本语义见 crates/runtime/src/mom/external.rs）。
//!
//! 测试内实现一个假 MOM-MCP（rmcp server 角色，内存 duplex 直连，走真实 MCP 协议），
//! 回包形状对照 MOM-MCP 锚点 `ee5834cf` 的网关契约：`get_run` → run 元数据信封、
//! `call_tool` → `{"ok":true,…}` 业务信封或 `{"ok":false,"code":…,"field":…}` 拒绝；
//! 读端写调用 ACCESS_DENIED（S1-b 守卫），执行端写调用登记幂等键并按换关联重放返回
//! `IDEMPOTENCY_CONFLICT`。MOM 侧用内存引擎 + s1 夹具案例（批准走既有 `approve`）。
//! 每个等待都有超时，来源卡住时测试失败而不是挂起。

use an_runtime::mom::{Engine, EventInput};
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
/// 假端来源工厂指纹（锚点 201ba473 形态：factory-v1:sha256:<hex>）。
const TEST_FINGERPRINT: &str = "factory-v1:sha256:3fa85f64d1c2b3a4";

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

/// 假端的业务行为开关（07/10/11 用例的故障/错配注入）。
#[derive(Clone, Copy, PartialEq)]
enum FakeMode {
    Normal,
    /// get_work_order 返回来源内不可见拒绝（WORK_ORDER_NOT_FOUND）。
    OrderNotFound,
    /// get_work_order 返回缺 ok 信封的载荷（响应错配）。
    Mismatch,
    /// 写调用返回来源确定拒绝（无业务副作用）。
    RejectWrite,
}

#[derive(Default)]
struct FakeWorld {
    calls: Vec<String>,
    orders: BTreeMap<String, String>,
    /// 受信执行端的写调用（call_tool 顶层参数原样记录）。
    writes: Vec<Value>,
    /// run 级幂等登记：幂等键 → 首次批准关联（换关联重放返回 IDEMPOTENCY_CONFLICT）。
    idem: BTreeMap<String, String>,
    /// 事件流（advance_to 生成；read_events 按 cursor 分页续读）。
    events: Vec<Value>,
    /// advance_to 幂等回执：(run_id, target_minute) → 首次回执（重放原样返回）。
    advance_receipts: BTreeMap<(String, u64), Value>,
}

/// 假端通道角色：读端写调用一律 ACCESS_DENIED（S1-b 守卫）；执行端放行写分支。
#[derive(Clone, Copy, PartialEq)]
enum FakeRole {
    ReadOnly,
    Execute,
}

struct FakeMomMcp {
    world: Arc<Mutex<FakeWorld>>,
    mode: Arc<Mutex<FakeMode>>,
    role: FakeRole,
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
            ..FakeWorld::default()
        }));
        let mode = Arc::new(Mutex::new(mode));
        let (link, _handle) =
            Self::spawn_shared(world.clone(), mode.clone(), FakeRole::ReadOnly).await;
        (link, world, mode)
    }

    /// 在共享 world/mode 上再起一条假端链接（读端与受信执行端各一条，共享运行库语义）。
    /// 返回服务任务句柄，供测试中止以模拟发送后传输中断。
    async fn spawn_shared(
        world: Arc<Mutex<FakeWorld>>,
        mode: Arc<Mutex<FakeMode>>,
        role: FakeRole,
    ) -> (Arc<McpMesLink>, tokio::task::JoinHandle<()>) {
        Self::spawn_shared_fp(world, mode, role, Some(TEST_FINGERPRINT)).await
    }

    /// 带/不带来源工厂指纹的假端（对照 MOM-MCP 锚点 `201ba473`：指纹只在受信执行端
    /// 的 `get_run`/`open_scenario` 返回；旧来源两端都不带）。
    async fn spawn_shared_fp(
        world: Arc<Mutex<FakeWorld>>,
        mode: Arc<Mutex<FakeMode>>,
        role: FakeRole,
        fingerprint: Option<&'static str>,
    ) -> (Arc<McpMesLink>, tokio::task::JoinHandle<()>) {
        let mut run = json!({
            "ok": true,
            "run_id": "run-1",
            "scenario_id": "cnc",
            "version": 2,
            "closed": false,
            "clock": 42,
            "event_cursor": 7,
            "cursor": 3,
            "settings_version": "set-2",
        });
        // 锚点行为：指纹仅在受信执行端（Execute access）随 get_run 返回。
        if role == FakeRole::Execute {
            if let Some(fp) = fingerprint {
                run["scenario_fingerprint"] = json!(fp);
            }
        }
        let server = Self {
            world,
            mode,
            role,
            run,
        };
        let (a, b) = tokio::io::duplex(64 * 1024);
        let (client_read, client_write) = tokio::io::split(a);
        let (server_read, server_write) = tokio::io::split(b);
        let handle = tokio::spawn(async move {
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
        (link, handle)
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
            // #750：受信推进（仅执行端；幂等键 (run_id, target_minute)，重放原回执）。
            "advance_to" => {
                if self.role != FakeRole::Execute {
                    json!({"ok":false,"code":"ACCESS_DENIED","field":"name"})
                } else {
                    let run_id = args["run_id"].as_str().unwrap_or("").to_string();
                    let target = args["target_minute"].as_u64().unwrap_or(0);
                    let key = (run_id.clone(), target);
                    let mut world = self.world.lock().unwrap();
                    if let Some(first) = world.advance_receipts.get(&key) {
                        first.clone()
                    } else {
                        // 每分钟生成一条事件（kind 随分钟变化，供落账断言）。
                        let seq = world.events.len() + 1; // src_seq 1 基
                        world.events.push(json!({
                            "minute": target,
                            "kind": format!("cnc_tick_{target}"),
                            "asset": "CNC-1",
                        }));
                        let receipt = json!({
                            "ok": true,
                            "run_id": run_id,
                            "committed_minute": target,
                            "event_cursor": seq,
                            "business_cursor": target,
                        });
                        world.advance_receipts.insert(key, receipt.clone());
                        receipt
                    }
                }
            }
            // 事件续读分页（实参 cursor/limit，返回 events + next_cursor）。
            "read_events" => {
                let cursor = args["cursor"].as_u64().unwrap_or(0);
                let limit = args["limit"].as_u64().unwrap_or(100);
                let world = self.world.lock().unwrap();
                let start = (cursor as usize).min(world.events.len());
                let end = ((cursor as usize) + limit as usize).min(world.events.len());
                let page: Vec<Value> = world.events[start..end].to_vec();
                // 真实 MOM-MCP read_events 的 page 信封带 ok（空页同样带）。
                json!({
                    "ok": true,
                    "events": page,
                    "next_cursor": if end < world.events.len() { json!(end) } else { Value::Null },
                })
            }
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
                    _ if self.role == FakeRole::ReadOnly => {
                        json!({"ok":false,"code":"ACCESS_DENIED","field":"name"})
                    }
                    // 受信执行端写调用：登记幂等键 → 批准关联；换关联重放冲突。
                    _ => {
                        let authorization_ref =
                            args["authorization_ref"].as_str().unwrap_or("").to_string();
                        let idem = args["arguments"]["idempotency_key"]
                            .as_str()
                            .unwrap_or("")
                            .to_string();
                        let mut world = self.world.lock().unwrap();
                        world.writes.push(args.clone());
                        if let Some(first) = world.idem.get(&idem) {
                            if *first != authorization_ref {
                                return Ok(
                                    CallToolResult::structured(json!({"ok":false,"code":"IDEMPOTENCY_CONFLICT","field":"idempotency_key"})).into(),
                                );
                            }
                        } else if !idem.is_empty() {
                            world.idem.insert(idem, authorization_ref.clone());
                        }
                        let mode = *self.mode.lock().unwrap();
                        if mode == FakeMode::RejectWrite {
                            return Ok(
                                CallToolResult::structured(json!({"ok":false,"code":"WORK_ORDER_NOT_FOUND","field":"work_order"})).into(),
                            );
                        }
                        json!({
                            "ok": true,
                            "run_id": args["run_id"],
                            "work_order": args["arguments"]["work_order"],
                            "authorization_ref": authorization_ref,
                        })
                    }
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

// ---------------------------------------------------------------------------
// P3 受信 Execute（RT-WAMCPMES-08～11）：MOM 引擎 + 假执行端
// ---------------------------------------------------------------------------

use std::sync::Arc as StdArc;

/// 内存引擎 + s1 夹具案例（推进到 WAITING_HUMAN）。`approve` 为 false 时不做案例卡批准。
fn engine_with_case(approve: bool) -> StdArc<Mutex<Engine>> {
    let mut e = Engine::memory().unwrap();
    let id = e.ingest(EventInput::s1("order", 497)).unwrap();
    e.ingest(EventInput::s1("vibration", 503)).unwrap();
    e.ingest(EventInput::s1("quality", 511)).unwrap();
    e.advance(514).unwrap();
    if approve {
        let revision = e.case(&id).unwrap().plan_revision;
        e.approve(&id, revision, "production", "supervisor")
            .unwrap();
    }
    StdArc::new(Mutex::new(e))
}

fn case_revision(engine: &StdArc<Mutex<Engine>>, case_id: &str) -> u64 {
    engine.lock().unwrap().case(case_id).unwrap().plan_revision
}

/// 读端 + 受信执行端（共享同一假运行库语义）+ 引擎的完整路由。
async fn full_server(
    world: Arc<Mutex<FakeWorld>>,
    mode: Arc<Mutex<FakeMode>>,
    engine: StdArc<Mutex<Engine>>,
) -> axum::Router {
    let (read, _read_handle) =
        FakeMomMcp::spawn_shared(world.clone(), mode.clone(), FakeRole::ReadOnly).await;
    let (exec, _exec_handle) = FakeMomMcp::spawn_shared(world, mode, FakeRole::Execute).await;
    router(
        WorldMcpMesState::with_link(read)
            .with_exec_link(exec)
            .with_engine(engine),
    )
}

async fn bind_run(client: &reqwest::Client, url: &str) -> String {
    let (_, bound) = post_json(client, url, "/bind", json!({"run_id": "run-1"})).await;
    bound["world_id"].as_str().unwrap().to_string()
}

fn exec_body(world_id: &str, case_id: &str, tool: &str, key: &str) -> Value {
    json!({
        "world_id": world_id,
        "case_id": case_id,
        "scope": "production",
        "tool": tool,
        "arguments": {"work_order": "WO-9"},
        "idempotency_key": key,
    })
}

/// RT-WAMCPMES-08：受信 Execute 正常路径——先登记动作再调来源，回执写回 MOM 动作账本；
/// 同键同载荷重放返回原执行且不再调来源。
#[tokio::test]
async fn rt_wamcpmes_08_execute_writes_receipt_to_mom_ledger() {
    let engine = engine_with_case(true);
    let case_id = engine.lock().unwrap().case_ids()[0].clone();
    let revision = case_revision(&engine, &case_id);
    let (_read, world, mode) = FakeMomMcp::start(FakeMode::Normal).await;
    let (url, _task) = spawn_router(full_server(world.clone(), mode, engine.clone()).await).await;
    let client = reqwest::Client::new();
    let world_id = bind_run(&client, &url).await;

    let expected_ref = format!("wa-mcpmes:{case_id}:{revision}:production");
    let (status, result) = post_json(
        &client,
        &url,
        "/execute",
        exec_body(&world_id, &case_id, "create_work_order", "idem-1"),
    )
    .await;
    assert_eq!(status, 200, "{result}");
    assert_eq!(result["already"], false);
    assert_eq!(result["provenance"], "mcpmes");
    assert_eq!(
        result["authorization_ref"], expected_ref,
        "批准关联原样回传"
    );
    assert_eq!(
        result["action_key"],
        format!("{case_id}:{revision}:production:create_work_order")
    );
    assert!(result["execution_id"]
        .as_str()
        .unwrap()
        .starts_with("exec-"));
    let execution_id = result["execution_id"].as_str().unwrap().to_string();

    // 来源收到一次写调用：顶层 authorization_ref + 业务参数内幂等键。
    let writes = world.lock().unwrap().writes.clone();
    assert_eq!(writes.len(), 1, "恰好一次来源写调用");
    assert_eq!(writes[0]["authorization_ref"], expected_ref);
    assert_eq!(writes[0]["arguments"]["idempotency_key"], "idem-1");

    // MOM 动作账本：动作已登记且回执落账（mcpmes-op:），案例转 VERIFYING。
    {
        let e = engine.lock().unwrap();
        let c = e.case(&case_id).unwrap();
        let action = &c.actions[&result["action_key"].as_str().unwrap().to_string()];
        assert_eq!(action.state, "ACCEPTED");
        assert!(
            action.receipt.starts_with("mcpmes-op:"),
            "receipt={}",
            action.receipt
        );
        assert_eq!(c.stage, "VERIFYING");
    }

    // 同键同载荷重放：原执行，不再调来源。
    let (status, replay) = post_json(
        &client,
        &url,
        "/execute",
        exec_body(&world_id, &case_id, "create_work_order", "idem-1"),
    )
    .await;
    assert_eq!(status, 200, "{replay}");
    assert_eq!(replay["already"], true);
    assert_eq!(replay["execution_id"], execution_id);
    assert_eq!(
        world.lock().unwrap().writes.len(),
        1,
        "重放不产生第二次来源写调用"
    );
}

/// RT-WAMCPMES-09：批准是发送前置——无批准/已取消 409、未知案例 400、scope 限定，
/// 全部零来源写调用、动作不登记。
#[tokio::test]
async fn rt_wamcpmes_09_execute_requires_valid_approval_and_scope() {
    let client = reqwest::Client::new();

    // (a) 无批准：409 APPROVAL_INVALID，动作不登记、零来源写调用。
    let engine = engine_with_case(false);
    let case_id = engine.lock().unwrap().case_ids()[0].clone();
    let (_read, world, mode) = FakeMomMcp::start(FakeMode::Normal).await;
    let (url, _task) = spawn_router(full_server(world.clone(), mode, engine.clone()).await).await;
    let world_id = bind_run(&client, &url).await;
    let (status, err) = post_json(
        &client,
        &url,
        "/execute",
        exec_body(&world_id, &case_id, "create_work_order", "k-a"),
    )
    .await;
    assert_eq!(status, 409, "{err}");
    assert_eq!(err["code"], "APPROVAL_INVALID");
    assert!(
        world.lock().unwrap().writes.is_empty(),
        "无批准不得发起来源写调用"
    );
    assert!(
        engine
            .lock()
            .unwrap()
            .case(&case_id)
            .unwrap()
            .actions
            .is_empty(),
        "无批准不得登记动作"
    );

    // (b) 未知案例：400 INVALID_ARGUMENT。
    let engine = engine_with_case(true);
    let (_read, world, mode) = FakeMomMcp::start(FakeMode::Normal).await;
    let (url, _task) = spawn_router(full_server(world.clone(), mode, engine.clone()).await).await;
    let world_id = bind_run(&client, &url).await;
    let (status, err) = post_json(
        &client,
        &url,
        "/execute",
        exec_body(&world_id, "case-none", "create_work_order", "k-b"),
    )
    .await;
    assert_eq!(status, 400, "{err}");
    assert_eq!(err["code"], "INVALID_ARGUMENT");

    // (c) 已取消案例：409 APPROVAL_INVALID，零来源写调用。
    let engine = engine_with_case(true);
    let case_id = engine.lock().unwrap().case_ids()[0].clone();
    engine.lock().unwrap().cancel(&case_id).unwrap();
    let (_read, world, mode) = FakeMomMcp::start(FakeMode::Normal).await;
    let (url, _task) = spawn_router(full_server(world.clone(), mode, engine.clone()).await).await;
    let world_id = bind_run(&client, &url).await;
    let (status, err) = post_json(
        &client,
        &url,
        "/execute",
        exec_body(&world_id, &case_id, "create_work_order", "k-c"),
    )
    .await;
    assert_eq!(status, 409, "{err}");
    assert_eq!(err["code"], "APPROVAL_INVALID");
    assert!(world.lock().unwrap().writes.is_empty());

    // (d) scope 限定：非 production 400。
    let engine = engine_with_case(true);
    let case_id = engine.lock().unwrap().case_ids()[0].clone();
    let (_read, world, mode) = FakeMomMcp::start(FakeMode::Normal).await;
    let (url, _task) = spawn_router(full_server(world.clone(), mode, engine.clone()).await).await;
    let world_id = bind_run(&client, &url).await;
    let mut body = exec_body(&world_id, &case_id, "create_work_order", "k-d");
    body["scope"] = json!("initial_response");
    let (status, err) = post_json(&client, &url, "/execute", body).await;
    assert_eq!(status, 400, "{err}");
    assert_eq!(err["code"], "INVALID_ARGUMENT");
}

/// RT-WAMCPMES-10：幂等冲突——世界层同键换工具 409 且零来源调用；来源级换批准关联
/// `IDEMPOTENCY_CONFLICT` 映射 409 并把动作记 FAILED。
#[tokio::test]
async fn rt_wamcpmes_10_idempotency_conflicts_at_world_and_source() {
    let client = reqwest::Client::new();

    // (a) 世界层：同键换工具 → 409 IDEMPOTENCY_CONFLICT，零来源调用。
    let engine = engine_with_case(true);
    let case_id = engine.lock().unwrap().case_ids()[0].clone();
    let (_read, world, mode) = FakeMomMcp::start(FakeMode::Normal).await;
    let (url, _task) = spawn_router(full_server(world.clone(), mode, engine.clone()).await).await;
    let world_id = bind_run(&client, &url).await;
    let (status, ok) = post_json(
        &client,
        &url,
        "/execute",
        exec_body(&world_id, &case_id, "create_work_order", "k-1"),
    )
    .await;
    assert_eq!(status, 200, "{ok}");
    let (status, err) = post_json(
        &client,
        &url,
        "/execute",
        exec_body(&world_id, &case_id, "hold_work_order", "k-1"),
    )
    .await;
    assert_eq!(status, 409, "{err}");
    assert_eq!(err["code"], "IDEMPOTENCY_CONFLICT");
    assert_eq!(world.lock().unwrap().writes.len(), 1, "冲突不得再调来源");

    // (b) 来源级：同 run+幂等键换批准关联 → MOM-MCP IDEMPOTENCY_CONFLICT → 409，动作 FAILED。
    let engine = engine_with_case(true);
    let case_id = engine.lock().unwrap().case_ids()[0].clone();
    let (_read, world, mode) = FakeMomMcp::start(FakeMode::Normal).await;
    // 预置 run 级幂等：同键已以另一批准关联登记（模拟另一世界/更早的执行）。
    world.lock().unwrap().idem.insert(
        "k-9".to_string(),
        "wa-mcpmes:other-case:1:production".to_string(),
    );
    let (url, _task) = spawn_router(full_server(world.clone(), mode, engine.clone()).await).await;
    let world_id = bind_run(&client, &url).await;
    let (status, err) = post_json(
        &client,
        &url,
        "/execute",
        exec_body(&world_id, &case_id, "create_work_order", "k-9"),
    )
    .await;
    assert_eq!(status, 409, "{err}");
    assert_eq!(err["code"], "IDEMPOTENCY_CONFLICT");
    let revision = case_revision(&engine, &case_id);
    let key = format!("{case_id}:{revision}:production:create_work_order");
    assert_eq!(
        engine.lock().unwrap().case(&case_id).unwrap().actions[&key].state,
        "FAILED",
        "来源确定拒绝（无业务副作用）应把动作记 FAILED"
    );
}

/// RT-WAMCPMES-11：来源确定拒绝 → FAILED + PARTIAL + 补偿事件；发送前失败 →
/// FAILED（确定未发送）；发送后传输中断 → UNKNOWN（不伪造回执）。
#[tokio::test]
async fn rt_wamcpmes_11_source_rejection_and_transport_uncertain() {
    let client = reqwest::Client::new();

    // (a) 来源确定拒绝：409 PRECONDITION_FAILED，动作 FAILED、案例 PARTIAL、补偿事件。
    let engine = engine_with_case(true);
    let case_id = engine.lock().unwrap().case_ids()[0].clone();
    let (_read, world, mode) = FakeMomMcp::start(FakeMode::RejectWrite).await;
    let (url, _task) = spawn_router(full_server(world.clone(), mode, engine.clone()).await).await;
    let world_id = bind_run(&client, &url).await;
    let (status, err) = post_json(
        &client,
        &url,
        "/execute",
        exec_body(&world_id, &case_id, "create_work_order", "k-r"),
    )
    .await;
    assert_eq!(status, 409, "{err}");
    assert_eq!(err["code"], "PRECONDITION_FAILED");
    let revision = case_revision(&engine, &case_id);
    let key = format!("{case_id}:{revision}:production:create_work_order");
    {
        let e = engine.lock().unwrap();
        let c = e.case(&case_id).unwrap();
        assert_eq!(c.actions[&key].state, "FAILED");
        assert_eq!(c.stage, "PARTIAL");
    }
    assert!(
        engine
            .lock()
            .unwrap()
            .events(&case_id, 0, 100)
            .unwrap()
            .iter()
            .any(|event| event.kind == "CompensationRequired"),
        "来源确定拒绝应发补偿事件"
    );

    // (b) 执行端拉起失败（发送前）：确定未发送、无业务副作用 → 动作 FAILED，503 WORLD_UNAVAILABLE。
    let engine = engine_with_case(true);
    let case_id = engine.lock().unwrap().case_ids()[0].clone();
    let (read, _world, _mode) = FakeMomMcp::start(FakeMode::Normal).await;
    let (url, _task) = spawn_router(router(
        WorldMcpMesState::with_link(read).with_engine(engine.clone()),
    ))
    .await;
    let world_id = bind_run(&client, &url).await;
    let (status, err) = post_json(
        &client,
        &url,
        "/execute",
        exec_body(&world_id, &case_id, "create_work_order", "k-u"),
    )
    .await;
    assert_eq!(status, 503, "{err}");
    assert_eq!(err["code"], "WORLD_UNAVAILABLE");
    let revision = case_revision(&engine, &case_id);
    let key = format!("{case_id}:{revision}:production:create_work_order");
    let (action_state, action_receipt) = {
        let e = engine.lock().unwrap();
        let action = &e.case(&case_id).unwrap().actions[&key];
        (action.state.clone(), action.receipt.clone())
    };
    assert_eq!(
        action_state, "FAILED",
        "发送前失败：确定未发送，动作记 FAILED"
    );
    assert!(
        action_receipt.starts_with("mcpmes-rejected:EXEC_CHANNEL_UNAVAILABLE"),
        "receipt={action_receipt}"
    );

    // (c) 发送后传输中断（执行端通道断开）：写是否送达不确定 → 动作 UNKNOWN，
    // 503 SOURCE_UNAVAILABLE，不伪造回执。
    let engine = engine_with_case(true);
    let case_id = engine.lock().unwrap().case_ids()[0].clone();
    let (read, _rhandle) =
        FakeMomMcp::spawn_shared(world_fixture(), mode_fixture(), FakeRole::ReadOnly).await;
    let (exec, exec_handle) =
        FakeMomMcp::spawn_shared(world_fixture(), mode_fixture(), FakeRole::Execute).await;
    let (url, _task) = spawn_router(router(
        WorldMcpMesState::with_link(read)
            .with_exec_link(exec)
            .with_engine(engine.clone()),
    ))
    .await;
    let world_id = bind_run(&client, &url).await;
    exec_handle.abort();
    let (status, err) = post_json(
        &client,
        &url,
        "/execute",
        exec_body(&world_id, &case_id, "create_work_order", "k-x"),
    )
    .await;
    assert_eq!(status, 503, "{err}");
    assert_eq!(err["code"], "SOURCE_UNAVAILABLE");
    let revision = case_revision(&engine, &case_id);
    let key = format!("{case_id}:{revision}:production:create_work_order");
    let (action_state, action_receipt) = {
        let e = engine.lock().unwrap();
        let action = &e.case(&case_id).unwrap().actions[&key];
        (action.state.clone(), action.receipt.clone())
    };
    assert_eq!(
        action_state, "UNKNOWN",
        "发送后传输中断记 UNKNOWN，不伪造回执"
    );
    assert!(
        action_receipt.starts_with("mcpmes-unknown:"),
        "receipt={action_receipt}"
    );
}

/// 独立假运行库（(c) 用例自建 world/mode）。
fn world_fixture() -> Arc<Mutex<FakeWorld>> {
    Arc::new(Mutex::new(FakeWorld {
        orders: BTreeMap::from([("WO-1".to_string(), "running".to_string())]),
        ..FakeWorld::default()
    }))
}

fn mode_fixture() -> Arc<Mutex<FakeMode>> {
    Arc::new(Mutex::new(FakeMode::Normal))
}

// ---------------------------------------------------------------------------
// 身份与审批契约 MOM 案例卡（D-77；#716 结论 PR #734）：RT-IDAPPR-07（HTTP 半边）/ 08
// ---------------------------------------------------------------------------

/// RT-IDAPPR-07（HTTP 半边，B7）：批准过期后受信 Execute 回 409 `APPROVAL_INVALID`，
/// 来源写调用数为零、动作不登记。
#[tokio::test]
async fn rt_idappr_07_expired_approval_rejected_at_execute_endpoint() {
    let engine = engine_with_case(true);
    let case_id = engine.lock().unwrap().case_ids()[0].clone();
    // 推进超过批准有效期（批准于 514，approval_ttl=5 分钟）。
    engine.lock().unwrap().advance(520).unwrap();
    let (_read, world, mode) = FakeMomMcp::start(FakeMode::Normal).await;
    let (url, _task) = spawn_router(full_server(world.clone(), mode, engine.clone()).await).await;
    let client = reqwest::Client::new();
    let world_id = bind_run(&client, &url).await;
    let (status, err) = post_json(
        &client,
        &url,
        "/execute",
        exec_body(&world_id, &case_id, "create_work_order", "k-exp"),
    )
    .await;
    assert_eq!(status, 409, "{err}");
    assert_eq!(err["code"], "APPROVAL_INVALID");
    assert!(
        world.lock().unwrap().writes.is_empty(),
        "失效批准不得发起来源写调用"
    );
    assert!(
        engine
            .lock()
            .unwrap()
            .case(&case_id)
            .unwrap()
            .actions
            .is_empty(),
        "失效批准不得登记动作"
    );
}

/// RT-IDAPPR-08（B6/B8）：批准记录含 `granted_at`；批准 → `authorization_ref` →
/// `execution_id` → 动作回执逐级可追溯；方案升版后旧修订的受信写入 409 且零来源调用。
#[tokio::test]
async fn rt_idappr_08_granted_at_trace_chain_and_stale_revision_rejected() {
    let client = reqwest::Client::new();

    // (a) 成功执行：批准记录含 granted_at（B8 补字段；Red→Green 的新行为），
    //     追溯链逐级可查。
    let engine = engine_with_case(true);
    let case_id = engine.lock().unwrap().case_ids()[0].clone();
    let revision = case_revision(&engine, &case_id);
    let record = serde_json::to_value(
        engine.lock().unwrap().case(&case_id).unwrap().approvals["production"].clone(),
    )
    .unwrap();
    assert_eq!(
        record["granted_at"],
        json!(514),
        "批准于 514，记录应含批准时间"
    );
    assert_eq!(record["plan_revision"], json!(revision));
    assert_eq!(record["approver"], "supervisor");
    let (_read, world, mode) = FakeMomMcp::start(FakeMode::Normal).await;
    let (url, _task) = spawn_router(full_server(world.clone(), mode, engine.clone()).await).await;
    let world_id = bind_run(&client, &url).await;
    let (status, result) = post_json(
        &client,
        &url,
        "/execute",
        exec_body(&world_id, &case_id, "create_work_order", "k-t"),
    )
    .await;
    assert_eq!(status, 200, "{result}");
    let expected_ref = format!("wa-mcpmes:{case_id}:{revision}:production");
    assert_eq!(result["authorization_ref"], expected_ref);
    let key = format!("{case_id}:{revision}:production:create_work_order");
    assert!(
        engine.lock().unwrap().case(&case_id).unwrap().actions[&key]
            .receipt
            .starts_with("mcpmes-op:"),
        "回执可从动作键追溯"
    );

    // (b) 方案升版（refresh_plan 清空批准并 +1 修订；批准随方案重置为既有语义）后
    //     用旧修订显式受信写入 → 409 APPROVAL_INVALID，零来源写调用、动作不登记。
    let engine = engine_with_case(true);
    let case_id = engine.lock().unwrap().case_ids()[0].clone();
    let old_revision = case_revision(&engine, &case_id);
    engine.lock().unwrap().refresh_plan(&case_id).unwrap();
    assert_eq!(case_revision(&engine, &case_id), old_revision + 1);
    assert!(
        !engine
            .lock()
            .unwrap()
            .case(&case_id)
            .unwrap()
            .approvals
            .contains_key("production"),
        "升版后旧批准已随方案清空"
    );
    let (_read, world, mode) = FakeMomMcp::start(FakeMode::Normal).await;
    let (url, _task) = spawn_router(full_server(world.clone(), mode, engine.clone()).await).await;
    let world_id = bind_run(&client, &url).await;
    let mut body = exec_body(&world_id, &case_id, "create_work_order", "k-old");
    body["plan_revision"] = json!(old_revision);
    let (status, err) = post_json(&client, &url, "/execute", body).await;
    assert_eq!(status, 409, "{err}");
    assert_eq!(err["code"], "APPROVAL_INVALID");
    assert!(
        world.lock().unwrap().writes.is_empty(),
        "旧修订不得发起来源写调用"
    );
    assert!(
        engine
            .lock()
            .unwrap()
            .case(&case_id)
            .unwrap()
            .actions
            .is_empty(),
        "旧修订不得登记动作"
    );
}

// ---------------------------------------------------------------------------
// SW-08 切片一（#762）：绑定记录与 bind 响应落工厂模型指纹（RT-WAMCPMES-14/15）
// ---------------------------------------------------------------------------

/// RT-WAMCPMES-14：Bind 带 run_id 时经受信端读取指纹，绑定记录与响应落 `factory_model`。
#[tokio::test]
async fn rt_wamcpmes_14_bind_records_factory_model_with_fingerprint() {
    let engine = engine_with_case(true);
    let (read, world, mode) = FakeMomMcp::start(FakeMode::Normal).await;
    let exec = FakeMomMcp::spawn_shared_fp(
        world.clone(),
        mode.clone(),
        FakeRole::Execute,
        Some(TEST_FINGERPRINT),
    )
    .await
    .0;
    let (url, _task) = spawn_router(router(
        WorldMcpMesState::with_link(read)
            .with_exec_link(exec)
            .with_engine(engine.clone()),
    ))
    .await;
    let client = reqwest::Client::new();
    let (status, bound) = post_json(&client, &url, "/bind", json!({"run_id": "run-1"})).await;
    assert_eq!(status, 200, "{bound}");
    let model = &bound["factory_model"];
    assert_eq!(model["scenario_id"], "cnc");
    assert_eq!(model["version"], 2);
    assert_eq!(model["scenario_fingerprint"], TEST_FINGERPRINT);
    assert_eq!(model["settings_version"], "set-2");
    assert_eq!(model["fingerprint_missing"], false);
    // 世界层幂等表外的绑定登记在响应里即可核（内部 BindRecord 与响应同源）。
    assert_eq!(bound["run_id"], "run-1");
}

/// RT-WAMCPMES-15：旧来源无指纹 → 指纹缺失降级（记场景编号+版本，`fingerprint_missing=true`）。
#[tokio::test]
async fn rt_wamcpmes_15_bind_degrades_when_source_has_no_fingerprint() {
    let engine = engine_with_case(true);
    let (read, world, mode) = FakeMomMcp::start(FakeMode::Normal).await;
    let exec = FakeMomMcp::spawn_shared_fp(world.clone(), mode.clone(), FakeRole::Execute, None)
        .await
        .0;
    let (url, _task) = spawn_router(router(
        WorldMcpMesState::with_link(read)
            .with_exec_link(exec)
            .with_engine(engine.clone()),
    ))
    .await;
    let client = reqwest::Client::new();
    let (status, bound) = post_json(&client, &url, "/bind", json!({"run_id": "run-1"})).await;
    assert_eq!(status, 200, "{bound}");
    let model = &bound["factory_model"];
    assert_eq!(model["scenario_id"], "cnc", "缺指纹仍记录场景编号");
    assert_eq!(model["version"], 2);
    assert_eq!(model["scenario_fingerprint"], Value::Null);
    assert_eq!(model["fingerprint_missing"], true);
}

// ---------------------------------------------------------------------------
// D-163 世界列表与看板事项（#792 切片一）：RT-WAMCPMES-16 / 17
// ---------------------------------------------------------------------------
use an_server::mom_world_directory::{router as directory_router, WorldDirectory};

fn directory_with(mcpmes: Option<WorldMcpMesState>) -> axum::Router {
    let mut directory = WorldDirectory::default();
    if let Some(state) = mcpmes {
        directory.set_mcpmes(state);
    }
    directory_router(directory)
}

/// RT-WAMCPMES-16：世界列表——绑定世界按冻结口径返回；空目录返回空数组。
#[tokio::test]
async fn rt_wamcpmes_16_world_list_carries_bound_entries_and_empty_default() {
    let client = reqwest::Client::new();
    // 空目录：空数组不报错。
    let (url, _task) = spawn_router(directory_with(None)).await;
    let body: Value = client
        .get(format!("{url}/api/world/list"))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(body["worlds"], json!([]), "空目录返回空数组：{body}");

    // 绑定后：条目按冻结口径返回。
    let engine = engine_with_case(true);
    let (read, world, mode) = FakeMomMcp::start(FakeMode::Normal).await;
    let state = WorldMcpMesState::with_link(read)
        .with_exec_link(
            FakeMomMcp::spawn_shared_fp(world, mode, FakeRole::Execute, Some(TEST_FINGERPRINT))
                .await
                .0,
        )
        .with_engine(engine.clone());
    let mcpmes_url = spawn_router(an_server::mom_world_mcpmes::router(state.clone()))
        .await
        .0;
    let (url, _task) = spawn_router(directory_with(Some(state))).await;
    let (_, bound) = post_json(&client, &mcpmes_url, "/bind", json!({"run_id": "run-1"})).await;
    let world_id = bound["world_id"].as_str().unwrap().to_string();
    let body: Value = client
        .get(format!("{url}/api/world/list"))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    let worlds = body["worlds"].as_array().unwrap();
    assert_eq!(worlds.len(), 1, "{body}");
    let entry = &worlds[0];
    assert_eq!(entry["world_id"], world_id);
    assert_eq!(entry["backend"], "mcpmes");
    assert_eq!(entry["provenance"], "simulated");
    assert_eq!(entry["access_mode"], "writable");
    assert!(entry["label"].is_string());
    assert_eq!(
        entry["factory_model"]["scenario_fingerprint"], TEST_FINGERPRINT,
        "factory_model 取自绑定登记"
    );
    assert_eq!(entry["run"]["run_id"], "run-1");
    assert_eq!(
        entry["run"]["status"],
        Value::Null,
        "首期口径：status 置 null"
    );
    assert_eq!(entry["run"]["committed_minute"], Value::Null);
    let body = body.to_string();
    assert!(!body.contains("sqlite"), "响应不得暴露内部实例代号");
    assert!(!body.contains("be0d0b1"), "响应不得暴露来源地址或锚点细节");
}

/// RT-WAMCPMES-17：事项卡摘要——本世界受信 Execute 过的案例按冻结字段返回；
/// 其余后端与未绑定 world_id 返回空列表。
#[tokio::test]
async fn rt_wamcpmes_17_world_cases_summary_and_empty_guards() {
    let client = reqwest::Client::new();
    let engine = engine_with_case(true);
    let case_id = engine.lock().unwrap().case_ids()[0].clone();
    let (read, world, mode) = FakeMomMcp::start(FakeMode::Normal).await;
    let state = WorldMcpMesState::with_link(read)
        .with_exec_link(
            FakeMomMcp::spawn_shared_fp(world, mode, FakeRole::Execute, Some(TEST_FINGERPRINT))
                .await
                .0,
        )
        .with_engine(engine.clone());
    let mcpmes_url = spawn_router(an_server::mom_world_mcpmes::router(state.clone()))
        .await
        .0;
    let (url, _task) = spawn_router(directory_with(Some(state))).await;
    let world_id = bind_run(&client, &mcpmes_url).await;
    let (status, ok) = post_json(
        &client,
        &mcpmes_url,
        "/execute",
        exec_body(&world_id, &case_id, "create_work_order", "k-17"),
    )
    .await;
    assert_eq!(status, 200, "{ok}");
    let body: Value = client
        .get(format!("{url}/api/world/mcpmes/cases"))
        .query(&[("world_id", world_id.as_str())])
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    let cases = body["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 1, "{body}");
    let summary = &cases[0];
    assert_eq!(summary["case_id"], case_id);
    assert_eq!(summary["world_id"], world_id);
    assert!(!summary["title"].as_str().unwrap().is_empty());
    assert_eq!(summary["stage"], "VERIFYING");
    assert!(summary["owner"].is_string());
    assert_eq!(summary["impact"], Value::Null, "#799 冻结置空");
    assert_eq!(summary["next_step"], Value::Null);
    assert_eq!(summary["resource_gaps"], json!([]));

    // 未绑定 world_id：空列表不报错。
    let body: Value = client
        .get(format!("{url}/api/world/mcpmes/cases"))
        .query(&[("world_id", "mcpmes-none")])
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(body["cases"], json!([]));
    // 其余后端：空列表。
    let body: Value = client
        .get(format!("{url}/api/world/mock/cases"))
        .query(&[("world_id", "mock-x")])
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(body["cases"], json!([]));
}

// ---------------------------------------------------------------------------
// S1-d P1（#749）：运行控制——每分钟提交单元与 play/pause/status（RT-WAMCPMES-19）
// ---------------------------------------------------------------------------

async fn play_json(client: &reqwest::Client, url: &str, body: Value) -> (u16, Value) {
    post_json(client, url, "/run/play", body).await
}

/// RT-WAMCPMES-19：play 有界推进（每分钟提交单元落账）→ until 到点 paused；
/// expected_minute 不一致 PRECONDITION_FAILED；同 request_id 重放原响应、
/// 异载荷 IDEMPOTENCY_CONFLICT；pause 与 GET /run 状态机。
#[tokio::test]
async fn rt_wamcpmes_19_run_control_play_pause_and_idempotency() {
    let engine = engine_with_case(true);
    let (read, world, mode) = FakeMomMcp::start(FakeMode::Normal).await;
    let state = WorldMcpMesState::with_link(read)
        .with_exec_link(
            FakeMomMcp::spawn_shared_fp(world, mode, FakeRole::Execute, Some(TEST_FINGERPRINT))
                .await
                .0,
        )
        .with_engine(engine.clone());
    let url = spawn_router(an_server::mom_world_mcpmes::router(state.clone()))
        .await
        .0;
    let client = reqwest::Client::new();
    let world_id = bind_run(&client, &url).await;

    // expected_minute 不一致 → PRECONDITION_FAILED（当前 0，给 1）。
    let (status, err_body) = play_json(
        &client,
        &url,
        json!({"world_id": world_id, "expected_minute": 1, "request_id": "rt19-a", "until_minute": 2}),
    )
    .await;
    assert_eq!(status, 409, "{err_body}");
    assert_eq!(err_body["code"], "PRECONDITION_FAILED");

    // 正常有界推进：until 2 → 每分钟提交单元 ×2，事件落账，状态 paused/until_reached。
    let (status, played) = play_json(
        &client,
        &url,
        json!({"world_id": world_id, "expected_minute": 0, "request_id": "rt19-b", "until_minute": 2}),
    )
    .await;
    assert_eq!(status, 200, "{played}");
    assert_eq!(played["status"], "paused");
    assert_eq!(played["committed_minute"], 2);
    assert_eq!(played["events_recorded"], 2);
    assert_eq!(played["stop_reason"], "until_reached");
    // 事件已持久（引擎账本读侧；src_seq 1 基）。
    {
        let e = engine.lock().unwrap();
        let events = e.world_events_after("run-1", 0, 100).unwrap();
        assert_eq!(events.len(), 2, "账本应记录 2 条事件");
        assert_eq!(events[0].src_seq, 1);
        let marks = e.world_watermarks("run-1").unwrap().unwrap();
        assert_eq!(marks.committed_minute, 2);
        assert_eq!(marks.event_cursor, 2);
    }

    // 同 request_id 同载荷重放 → 原响应；异载荷 → IDEMPOTENCY_CONFLICT。
    let (status, replay) = play_json(
        &client,
        &url,
        json!({"world_id": world_id, "expected_minute": 0, "request_id": "rt19-b", "until_minute": 2}),
    )
    .await;
    assert_eq!(status, 200, "{replay}");
    assert_eq!(replay, played, "同键同载荷返回原响应");
    let (status, conflict) = play_json(
        &client,
        &url,
        json!({"world_id": world_id, "expected_minute": 0, "request_id": "rt19-b", "until_minute": 3}),
    )
    .await;
    assert_eq!(status, 409, "{conflict}");
    assert_eq!(conflict["code"], "IDEMPOTENCY_CONFLICT");

    // GET /run：paused、committed 2。
    let body: Value = client
        .get(format!("{url}{API}/run"))
        .query(&[("world_id", world_id.as_str())])
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(body["status"], "paused");
    assert_eq!(body["committed_minute"], 2);
    assert_eq!(body["stop_reason"], "until_reached");

    // pause：user_paused。
    let (status, paused) = post_json(
        &client,
        &url,
        "/run/pause",
        json!({"world_id": world_id, "expected_minute": 2, "request_id": "rt19-p"}),
    )
    .await;
    assert_eq!(status, 200, "{paused}");
    assert_eq!(paused["status"], "paused");
    assert_eq!(paused["stop_reason"], "user_paused");
}
