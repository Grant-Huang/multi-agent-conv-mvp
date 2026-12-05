//! World Adapter S1-a（#684）：MOM-MCP Mock MES 模拟世界（模式 `des_dynamic`）。
//! P1：绑定与健康探测；P2：Observe 读路径（get_run / 业务查询 → `objects[]`，
//! 工单按 WORLD_ADAPTER §7.1 只读切片，空游标语义，`provenance=mcpmes` 模拟标识）。
//! 受信 Execute 随 P3 落地。调用链见 docs/mom/MOM_MCP_ALIGNMENT.md §4.1；
//! 跨仓锚点：MOM-MCP `ee5834cff3e940af3702e1d05f632c182d90af49`（PR #214 合入后 master）。
//!
//! 超时、取消与清理（子进程）：握手 10 秒、每次工具调用 30 秒超时；子进程 `kill_on_drop`，
//! 链接被替换或失效时进程一并结束。MOM-MCP 的 run 状态在 SQLite 运行库持久（读端与受信端
//! 共享同一 db），本进程重启或 MOM-MCP 进程退出后，下一次请求重新拉起读端并按 `get_run`
//! 恢复读取（RELEASE 约定：重连后先确认运行状态）。链接缓存串行化拉起（握手最长 10 秒内
//! 并发请求排队），不并发起多个读端进程。
//!
//! 错误映射（§4.3/§7.1 对模拟世界口径）：来源进程/传输失败 → 503 `SOURCE_UNAVAILABLE`
//! （不回退模拟数据，MX-10——本世界本身就是模拟，失败不产生伪造投影）；`mcpmes_db`
//! 未配置 → 503 `WORLD_UNAVAILABLE`；来源内工单不可见 → 404 `ORDER_NOT_VISIBLE`；
//! 绑定运行不存在/已关闭 → 503 `WORLD_UNAVAILABLE`；其余来源拒绝与响应错配 →
//! 502 `INVALID_SOURCE_RESPONSE`。读路径每次读取一次，不自动重试（§7.1 重试姿势）。

use axum::{
    extract::State,
    routing::{get, post},
    Json, Router,
};
use rmcp::{
    model::CallToolRequestParams, service::RunningService, transport::async_rw::AsyncRwTransport,
    RoleClient, ServiceExt,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::process::{Child, Command};

pub const MODE: &str = "des_dynamic";
pub const BACKEND: &str = "mcpmes";
/// 公开契约协议版本（WORLD_ADAPTER §4）。
pub const PROTOCOL_VERSION: u32 = 1;
/// 模拟标识：与 production / fixture 严格区分（§7.1，CH-P8）；界面 fallback 显示「模拟」。
pub const PROVENANCE: &str = "mcpmes";
/// 宿主 Mock MES 只读切片映射基线（§7.1 `mapping_version`；本体归一状态未发布前
/// `normalized_status` 恒为 null、`mapping_issue=unmapped`）。
pub const MAPPING_VERSION: &str = "mock-0.1";

const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(10);
const CALL_TIMEOUT: Duration = Duration::from_secs(30);

/// MOM-MCP 读端调用失败分类（映射见模块注释）。
#[derive(Debug, thiserror::Error)]
pub enum McpMesError {
    /// 来源进程拉起/握手/调用失败（传输层）。
    #[error("Mock MES 来源不可用：{0}")]
    SourceUnavailable(String),
    /// 世界自身不可用（运行库未配置、绑定运行不存在或已关闭）。
    #[error("Mock MES 世界不可用：{0}")]
    WorldUnavailable(String),
    /// 来源响应错配（缺结构化内容、缺 ok 信封或投影字段缺失）。
    #[error("Mock MES 来源响应无效：{0}")]
    InvalidResponse(String),
    /// MOM-MCP 结构化业务拒绝（`{"ok":false,"code":…,"field":…}`）。
    #[error("Mock MES 拒绝 {code}（{field}）")]
    Rejected { code: String, field: String },
}

/// 一条到 MOM-MCP 读端（`stdio --world-read-only`）的已握手 MCP 连接。
/// 生产路径经 [`McpMesLink::spawn`] 拉起子进程；测试与未来非 stdio 端点经
/// [`McpMesLink::connect`] 直连传输。
pub struct McpMesLink {
    client: RunningService<RoleClient, ()>,
    /// 子进程句柄；`None` = 进程内直连（测试）。`kill_on_drop` 保证释放即结束。
    child: Option<Child>,
}

impl McpMesLink {
    /// 拉起 MOM-MCP 读端子进程并完成 MCP 握手（10 秒超时）。
    pub async fn spawn(command: &str, db: &str) -> Result<Arc<Self>, McpMesError> {
        let mut child = Command::new(command)
            .args(["stdio", "--db", db, "--world-read-only"])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .map_err(|e| McpMesError::SourceUnavailable(format!("cannot start {command}: {e}")))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| McpMesError::SourceUnavailable("mom-mcp stdout".into()))?;
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| McpMesError::SourceUnavailable("mom-mcp stdin".into()))?;
        let client = match Self::handshake(stdout, stdin).await {
            Ok(client) => client,
            Err(e) => {
                // 握手失败即结束子进程（kill_on_drop 在 child drop 时触发）。
                let _ = child.kill().await;
                return Err(e);
            }
        };
        Ok(Arc::new(Self {
            client,
            child: Some(child),
        }))
    }

    /// 在给定传输上连接 MOM-MCP 读端（测试注入与未来非 stdio 端点用）。
    #[doc(hidden)]
    pub async fn connect(
        read: impl AsyncRead + Send + Unpin + 'static,
        write: impl AsyncWrite + Send + Unpin + 'static,
    ) -> Result<Arc<Self>, McpMesError> {
        Ok(Arc::new(Self {
            client: Self::handshake(read, write).await?,
            child: None,
        }))
    }

    async fn handshake(
        read: impl AsyncRead + Send + Unpin + 'static,
        write: impl AsyncWrite + Send + Unpin + 'static,
    ) -> Result<RunningService<RoleClient, ()>, McpMesError> {
        tokio::time::timeout(
            HANDSHAKE_TIMEOUT,
            ().serve(AsyncRwTransport::new(read, write)),
        )
        .await
        .map_err(|_| McpMesError::SourceUnavailable("handshake timed out".into()))?
        .map_err(|e| McpMesError::SourceUnavailable(format!("handshake failed: {e}")))
    }

    /// 子进程仍在（进程内直连恒视为存活）。失效链接由 [`WorldMcpMesState::ensure_link`] 替换。
    pub fn healthy(&self) -> bool {
        match &self.child {
            None => true,
            Some(child) => child.id().is_some(),
        }
    }

    /// 调用 MOM-MCP 网关工具：结构化信封 `{"ok":…}`；传输失败/超时归来源不可用，
    /// `ok:false` 归业务拒绝，缺信封或缺结构化内容归响应错配。
    async fn call_gateway(&self, tool: &str, args: Value) -> Result<Value, McpMesError> {
        let Some(args) = args.as_object().cloned() else {
            return Err(McpMesError::InvalidResponse(format!(
                "{tool} arguments must be an object"
            )));
        };
        let result = tokio::time::timeout(
            CALL_TIMEOUT,
            self.client
                .peer()
                .call_tool(CallToolRequestParams::new(tool.to_string()).with_arguments(args)),
        )
        .await
        .map_err(|_| McpMesError::SourceUnavailable(format!("{tool} timed out")))?
        .map_err(|e| McpMesError::SourceUnavailable(format!("{tool}: {e}")))?;
        if result.is_error == Some(true) {
            return Err(McpMesError::SourceUnavailable(format!(
                "{tool} rejected at transport level"
            )));
        }
        let content = result
            .structured_content
            .ok_or_else(|| McpMesError::InvalidResponse(format!("{tool} 无结构化回包")))?;
        if content.get("ok").is_none() {
            return Err(McpMesError::InvalidResponse(format!(
                "{tool} 回包缺少 ok 信封"
            )));
        }
        if content["ok"] == false {
            let code = content["code"].as_str().unwrap_or("UNKNOWN").to_string();
            let field = content["field"].as_str().unwrap_or("").to_string();
            return Err(McpMesError::Rejected { code, field });
        }
        Ok(content)
    }

    /// 读运行元数据（MOM-MCP `get_run`）。
    pub async fn get_run(&self, run_id: &str) -> Result<Value, McpMesError> {
        self.call_gateway("get_run", json!({ "run_id": run_id }))
            .await
    }

    /// 调用只读业务工具（MOM-MCP `call_tool`；读端只放行 read effect 工具，
    /// 写调用由 MOM-MCP S1-b 守卫拒绝——宿主侧工具面收敛在 P4）。
    pub async fn call_business(
        &self,
        run_id: &str,
        name: &str,
        arguments: Value,
    ) -> Result<Value, McpMesError> {
        let mut args = json!({ "run_id": run_id, "name": name });
        args["arguments"] = arguments;
        self.call_gateway("call_tool", args).await
    }
}

/// 一个已登记的世界绑定（P2：世界 → run 指向；会话级授权分区随 P3 落地）。
#[derive(Debug, Clone)]
struct BindRecord {
    run_id: Option<String>,
}

/// mcpmes 世界路由状态：配置、链接缓存与绑定登记。
#[derive(Clone)]
pub struct WorldMcpMesState {
    command: String,
    db: String,
    /// 已握手的读端链接；失效即替换，串行拉起。
    link: Arc<tokio::sync::Mutex<Option<Arc<McpMesLink>>>>,
    binds: Arc<Mutex<BTreeMap<String, BindRecord>>>,
}

impl WorldMcpMesState {
    /// 生产构造：MOM-MCP 命令与运行库路径（`[mom] mcpmes_mcp` / `mcpmes_db`）。
    pub fn with_config(command: impl Into<String>, db: impl Into<String>) -> Self {
        Self {
            command: command.into(),
            db: db.into(),
            link: Arc::new(tokio::sync::Mutex::new(None)),
            binds: Arc::new(Mutex::new(BTreeMap::new())),
        }
    }

    /// 仅命令（P1 骨架形态；运行库未配置时 Observe 报告世界不可用）。
    pub fn with_command(command: impl Into<String>) -> Self {
        Self::with_config(command, String::new())
    }

    /// 测试注入已握手链接（不经子进程）。
    #[doc(hidden)]
    pub fn with_link(link: Arc<McpMesLink>) -> Self {
        Self {
            command: String::new(),
            db: String::new(),
            link: Arc::new(tokio::sync::Mutex::new(Some(link))),
            binds: Arc::new(Mutex::new(BTreeMap::new())),
        }
    }

    /// 取可用链接：缓存存活则复用；否则按配置拉起（`mcpmes_db` 未配置 → 世界不可用）。
    async fn ensure_link(&self) -> Result<Arc<McpMesLink>, McpMesError> {
        let mut guard = self.link.lock().await;
        if let Some(link) = guard.as_ref() {
            if link.healthy() {
                return Ok(link.clone());
            }
            *guard = None;
        }
        if self.db.trim().is_empty() {
            return Err(McpMesError::WorldUnavailable(
                "[mom] mcpmes_db 未配置，无法连接 Mock MES 读端".into(),
            ));
        }
        if self.command.trim().is_empty() {
            return Err(McpMesError::SourceUnavailable(
                "[mom] mcpmes_mcp 未配置".into(),
            ));
        }
        let link = McpMesLink::spawn(self.command.trim(), self.db.trim()).await?;
        *guard = Some(link.clone());
        Ok(link)
    }

    /// 调用失败后丢弃缓存链接（子进程随之结束），下次请求重新拉起。
    async fn invalidate_link(&self) {
        *self.link.lock().await = None;
    }

    /// 仅传输层失败丢弃链接；业务拒绝（响应错配除外）是确定性的，链接仍可用。
    async fn drop_link_on_transport_failure(&self, error: &McpMesError) {
        if matches!(
            error,
            McpMesError::SourceUnavailable(_) | McpMesError::InvalidResponse(_)
        ) {
            self.invalidate_link().await;
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BindBody {
    #[serde(default)]
    pub request_id: Option<String>,
    /// 绑定目标 run（S1-a：世界指向一个 Mock MES 运行）。给出时经 `get_run` 校验存在。
    #[serde(default)]
    pub run_id: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct BindResult {
    pub world_id: String,
    pub mode: &'static str,
    pub backend: &'static str,
    pub protocol_version: u32,
    pub run_id: Option<String>,
}

/// Observe 快照响应骨架（§4.1 + §7.1 空游标）。
fn observe_envelope(
    world_id: &str,
    request_id: Option<&str>,
    as_of: &str,
    objects: Vec<Value>,
) -> Value {
    json!({
        "protocol_version": PROTOCOL_VERSION,
        "request_id": request_id,
        "world_id": world_id,
        "mode": MODE,
        "backend": BACKEND,
        "provenance": PROVENANCE,
        "as_of": as_of,
        "cursor": Value::Null,
        "publish_seq": Value::Null,
        "events": [],
        "consistency": "per_source",
        "objects": objects,
    })
}

/// get_run 投影为 run 对象（state 携带 MOM-MCP run 元数据）。
fn run_object(run: &Value, run_id: &str, as_of: &str) -> Value {
    json!({
        "ref": { "type": "run", "id": run_id },
        "source": BACKEND,
        "observed_at": as_of,
        "state": {
            "run_id": run["run_id"],
            "scenario_id": run["scenario_id"],
            "version": run["version"],
            "closed": run["closed"],
            "clock": run["clock"],
            "event_cursor": run["event_cursor"],
        },
    })
}

/// Mock MES 工单投影为 §7.1 只读切片。缺可靠来源版本时不设 `object_version`（不得伪造）。
fn work_order_object(id: &str, status: &str, as_of: &str) -> Value {
    json!({
        "ref": { "type": "work_order", "id": id },
        "source": BACKEND,
        "observed_at": as_of,
        "state": {
            "display_number": id,
            "source_status": status,
            "normalized_status": Value::Null,
            "mapping_version": MAPPING_VERSION,
            "mapping_issue": "unmapped",
        },
    })
}

type ApiError = (axum::http::StatusCode, Json<Value>);

fn err(
    status: axum::http::StatusCode,
    code: &str,
    message: impl std::fmt::Display,
    request_id: Option<&str>,
) -> ApiError {
    (
        status,
        Json(json!({
            "code": code,
            "message": message.to_string(),
            "request_id": request_id,
        })),
    )
}

/// 来源错误 → 公开错误映射（模块注释中的对照表）。
fn map_source_error(error: McpMesError, request_id: Option<&str>) -> ApiError {
    use axum::http::StatusCode;
    match error {
        McpMesError::SourceUnavailable(detail) => err(
            StatusCode::SERVICE_UNAVAILABLE,
            "SOURCE_UNAVAILABLE",
            format!("Mock MES 来源不可用（不回退模拟数据）：{detail}"),
            request_id,
        ),
        McpMesError::WorldUnavailable(detail) => err(
            StatusCode::SERVICE_UNAVAILABLE,
            "WORLD_UNAVAILABLE",
            detail,
            request_id,
        ),
        McpMesError::InvalidResponse(detail) => err(
            StatusCode::BAD_GATEWAY,
            "INVALID_SOURCE_RESPONSE",
            detail,
            request_id,
        ),
        McpMesError::Rejected { code, field } => match code.as_str() {
            "WORK_ORDER_NOT_FOUND" => err(
                StatusCode::NOT_FOUND,
                "ORDER_NOT_VISIBLE",
                "工单在 Mock MES 来源内不可见",
                request_id,
            ),
            "RUN_NOT_FOUND" | "RUN_CLOSED" => err(
                StatusCode::SERVICE_UNAVAILABLE,
                "WORLD_UNAVAILABLE",
                format!("绑定的运行不存在或已关闭（{code} / {field}）"),
                request_id,
            ),
            other => err(
                StatusCode::BAD_GATEWAY,
                "INVALID_SOURCE_RESPONSE",
                format!("来源拒绝（{other} / {field}）"),
                request_id,
            ),
        },
    }
}

fn binding_of(state: &WorldMcpMesState, world_id: &str) -> Option<BindRecord> {
    state
        .binds
        .lock()
        .ok()
        .and_then(|binds| binds.get(world_id).cloned())
}

/// P1：绑定——世界 id 与模式标识；P2：可带 `run_id` 并经 `get_run` 校验存在。
/// 校验需要来源（拉起读端）；来源不可用时绑定失败（503），不登记半截绑定。
async fn bind_world(
    State(state): State<WorldMcpMesState>,
    Json(body): Json<BindBody>,
) -> Result<Json<BindResult>, ApiError> {
    let run_id = body
        .run_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from);
    if let Some(run_id) = &run_id {
        let link = state
            .ensure_link()
            .await
            .map_err(|e| map_source_error(e, body.request_id.as_deref()))?;
        match link.get_run(run_id).await {
            Ok(_) => {}
            Err(McpMesError::Rejected { code, field }) => {
                return match code.as_str() {
                    "RUN_NOT_FOUND" | "RUN_CLOSED" => Err(err(
                        axum::http::StatusCode::BAD_REQUEST,
                        "INVALID_ARGUMENT",
                        format!("绑定的 run 不存在或已关闭（{code} / {field}）"),
                        body.request_id.as_deref(),
                    )),
                    _ => Err(map_source_error(
                        McpMesError::Rejected { code, field },
                        body.request_id.as_deref(),
                    )),
                };
            }
            Err(e) => {
                state.invalidate_link().await;
                return Err(map_source_error(e, body.request_id.as_deref()));
            }
        }
    }
    let world_id = format!("{BACKEND}-{}", an_core::new_id("w"));
    state.binds.lock().ok().and_then(|mut binds| {
        binds.insert(
            world_id.clone(),
            BindRecord {
                run_id: run_id.clone(),
            },
        )
    });
    Ok(Json(BindResult {
        world_id,
        mode: MODE,
        backend: BACKEND,
        protocol_version: PROTOCOL_VERSION,
        run_id,
    }))
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
enum ObserveSelection {
    Run {},
    WorkOrder {
        id: String,
    },
    WorkOrders {
        #[serde(default)]
        limit: Option<u64>,
    },
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ObserveBody {
    world_id: String,
    #[serde(default)]
    request_id: Option<String>,
    #[serde(default)]
    selection: Option<ObserveSelection>,
}

/// P2：Observe 快照——run 元数据或 Mock MES 工单投影（§7.1 切片）。
/// 空游标语义：单来源快照、无订阅流，`cursor=null`、`publish_seq=null`、`events=[]`；
/// 事件续读按 §4.2 Subscribe 随后继 PR 落地。每次读取一次，不自动重试。
async fn observe(
    State(state): State<WorldMcpMesState>,
    Json(body): Json<ObserveBody>,
) -> Result<Json<Value>, ApiError> {
    let request_id = body.request_id.as_deref();
    let Some(bind) = binding_of(&state, &body.world_id) else {
        return Err(err(
            axum::http::StatusCode::NOT_FOUND,
            "WORLD_NOT_FOUND",
            "世界不存在或未绑定",
            request_id,
        ));
    };
    let Some(run_id) = bind.run_id.clone() else {
        return Err(err(
            axum::http::StatusCode::BAD_REQUEST,
            "INVALID_ARGUMENT",
            "世界未绑定 run；先经 /bind 指定 run_id",
            request_id,
        ));
    };
    let link = match state.ensure_link().await {
        Ok(link) => link,
        Err(e) => return Err(map_source_error(e, request_id)),
    };
    // run 元数据先行：提供 as_of（仿真时钟）并确认运行仍可读（读取不推进共享时钟）。
    let run = match link.get_run(&run_id).await {
        Ok(run) => run,
        Err(e) => {
            state.drop_link_on_transport_failure(&e).await;
            return Err(map_source_error(e, request_id));
        }
    };
    let clock = run["clock"].as_u64().unwrap_or(0);
    let as_of = format!("sim:{clock}");
    let objects = match body.selection.unwrap_or(ObserveSelection::Run {}) {
        ObserveSelection::Run {} => vec![run_object(&run, &run_id, &as_of)],
        ObserveSelection::WorkOrder { id } => {
            let id = id.trim();
            if id.is_empty() {
                return Err(err(
                    axum::http::StatusCode::BAD_REQUEST,
                    "INVALID_WORK_ORDER_SELECTION",
                    "工单引用为空",
                    request_id,
                ));
            }
            let order = match link
                .call_business(&run_id, "get_work_order", json!({ "work_order": id }))
                .await
            {
                Ok(order) => order,
                Err(e) => {
                    state.drop_link_on_transport_failure(&e).await;
                    return Err(map_source_error(e, request_id));
                }
            };
            let Some(status) = order["status"].as_str() else {
                state
                    .drop_link_on_transport_failure(&McpMesError::InvalidResponse(
                        "get_work_order 回包缺少 status".into(),
                    ))
                    .await;
                return Err(map_source_error(
                    McpMesError::InvalidResponse("get_work_order 回包缺少 status".into()),
                    request_id,
                ));
            };
            vec![work_order_object(id, status, &as_of)]
        }
        ObserveSelection::WorkOrders { limit } => {
            if limit.is_some_and(|l| l == 0 || l > 200) {
                return Err(err(
                    axum::http::StatusCode::BAD_REQUEST,
                    "INVALID_ARGUMENT",
                    "limit 超出范围（1..=200）",
                    request_id,
                ));
            }
            let mut arguments = Map::new();
            if let Some(limit) = limit {
                arguments.insert("limit".into(), json!(limit));
            }
            let listed = match link
                .call_business(&run_id, "list_work_orders", Value::Object(arguments))
                .await
            {
                Ok(listed) => listed,
                Err(e) => {
                    state.drop_link_on_transport_failure(&e).await;
                    return Err(map_source_error(e, request_id));
                }
            };
            let Some(orders) = listed["orders"].as_array() else {
                state
                    .drop_link_on_transport_failure(&McpMesError::InvalidResponse(
                        "list_work_orders 回包缺少 orders".into(),
                    ))
                    .await;
                return Err(map_source_error(
                    McpMesError::InvalidResponse("list_work_orders 回包缺少 orders".into()),
                    request_id,
                ));
            };
            orders
                .iter()
                .filter_map(|order| {
                    let id = order["work_order"].as_str()?;
                    let status = order["status"].as_str()?;
                    Some(work_order_object(id, status, &as_of))
                })
                .collect()
        }
    };
    Ok(Json(observe_envelope(
        &body.world_id,
        request_id,
        &as_of,
        objects,
    )))
}

/// 健康探测（契约 K4）：不回显命令路径与运行库路径（服务端配置不外泄）。
async fn health(State(state): State<WorldMcpMesState>) -> Json<Value> {
    Json(json!({
        "ok": !state.command.trim().is_empty(),
        "db_configured": !state.db.trim().is_empty(),
        "mode": MODE,
        "backend": BACKEND,
        "probe": "GET /api/world/mcpmes/health",
        "note": "S1-a/P2：Observe 已挂载；受信 Execute 随 P3 落地",
    }))
}

pub fn router(state: WorldMcpMesState) -> Router {
    Router::new()
        .route(&format!("/api/world/{BACKEND}/bind"), post(bind_world))
        .route(&format!("/api/world/{BACKEND}/observe"), post(observe))
        .route(&format!("/api/world/{BACKEND}/health"), get(health))
        .with_state(state)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bind_result_carries_mode_backend_and_run() {
        let BindResult {
            mode,
            backend,
            run_id,
            ..
        } = BindResult {
            world_id: "w".into(),
            mode: MODE,
            backend: BACKEND,
            protocol_version: 1,
            run_id: Some("run-1".into()),
        };
        assert_eq!(mode, "des_dynamic");
        assert_eq!(backend, "mcpmes");
        assert_eq!(run_id, Some("run-1".into()));
    }

    #[test]
    fn work_order_projection_carries_d55_slice() {
        let object = work_order_object("WO-1", "running", "sim:42");
        let state = &object["state"];
        assert_eq!(state["display_number"], "WO-1");
        assert_eq!(state["source_status"], "running");
        assert_eq!(state["normalized_status"], Value::Null);
        assert_eq!(state["mapping_version"], MAPPING_VERSION);
        assert_eq!(state["mapping_issue"], "unmapped");
        assert!(
            object.get("object_version").is_none(),
            "缺可靠版本时省略 object_version"
        );
        assert_eq!(object["source"], BACKEND);
    }

    #[test]
    fn observe_envelope_carries_mode_marker_and_empty_cursor() {
        let envelope = observe_envelope("mcpmes-w", Some("req"), "sim:7", vec![]);
        assert_eq!(envelope["mode"], "des_dynamic");
        assert_eq!(envelope["provenance"], "mcpmes");
        assert_eq!(envelope["cursor"], Value::Null);
        assert_eq!(envelope["publish_seq"], Value::Null);
        assert_eq!(envelope["events"], json!([]));
        assert_eq!(envelope["consistency"], "per_source");
    }

    #[test]
    fn source_errors_map_to_public_codes() {
        use axum::http::StatusCode;
        let (status, Json(body)) =
            map_source_error(McpMesError::SourceUnavailable("spawn failed".into()), None);
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(body["code"], "SOURCE_UNAVAILABLE");
        let (status, Json(body)) = map_source_error(
            McpMesError::Rejected {
                code: "WORK_ORDER_NOT_FOUND".into(),
                field: "work_order".into(),
            },
            None,
        );
        assert_eq!(status, StatusCode::NOT_FOUND);
        assert_eq!(body["code"], "ORDER_NOT_VISIBLE");
        let (status, Json(body)) = map_source_error(
            McpMesError::Rejected {
                code: "MYSTERY".into(),
                field: "x".into(),
            },
            None,
        );
        assert_eq!(status, StatusCode::BAD_GATEWAY);
        assert_eq!(body["code"], "INVALID_SOURCE_RESPONSE");
        let (status, Json(body)) =
            map_source_error(McpMesError::InvalidResponse("bad envelope".into()), None);
        assert_eq!(status, StatusCode::BAD_GATEWAY);
        assert_eq!(body["code"], "INVALID_SOURCE_RESPONSE");
    }
}
