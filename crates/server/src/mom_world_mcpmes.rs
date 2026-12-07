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
        Self::spawn_with_mode(command, db, "--world-read-only").await
    }

    /// 拉起 MOM-MCP 受信执行端子进程（`stdio --db <db> --world-execute`；宿主独占通道，
    /// 与读端共享同一运行库）。 Execute 随 P3 只由服务层内部调用，不进 Agent 工具面。
    pub async fn spawn_execute(command: &str, db: &str) -> Result<Arc<Self>, McpMesError> {
        Self::spawn_with_mode(command, db, "--world-execute").await
    }

    async fn spawn_with_mode(
        command: &str,
        db: &str,
        mode: &'static str,
    ) -> Result<Arc<Self>, McpMesError> {
        let mut child = Command::new(command)
            .args(["stdio", "--db", db, mode])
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

    /// 受信推进到绝对分钟（#750：`advance_to(run_id, target_minute)`，仅宿主独占的
    /// `--world-execute` 端；幂等键 `(run_id, target_minute)`，重放返回原回执）。
    pub async fn advance_to(&self, run_id: &str, target_minute: u64) -> Result<Value, McpMesError> {
        self.call_gateway(
            "advance_to",
            json!({ "run_id": run_id, "target_minute": target_minute }),
        )
        .await
    }

    /// 从游标续读事件分页（MOM-MCP `read_events`：实参 cursor/limit，返回
    /// `events` + `next_cursor`；读完空页即当前已提交点）。
    pub async fn read_events_page(
        &self,
        run_id: &str,
        cursor: u64,
        limit: u64,
    ) -> Result<Value, McpMesError> {
        self.call_gateway(
            "read_events",
            json!({ "run_id": run_id, "cursor": cursor, "limit": limit }),
        )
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

    /// 受信执行端的业务写调用（P3）：`call_tool` 顶层带宿主签发的 `authorization_ref`
    /// （批准关联串；MOM-MCP 原样回显并按 run+幂等键拒绝换关联重放），业务参数内含
    /// 幂等键。仅由服务层 Execute 路径调用。
    pub async fn call_business_authorized(
        &self,
        run_id: &str,
        name: &str,
        arguments: Value,
        authorization_ref: &str,
    ) -> Result<Value, McpMesError> {
        let mut args = json!({
            "run_id": run_id,
            "name": name,
            "authorization_ref": authorization_ref,
        });
        args["arguments"] = arguments;
        self.call_gateway("call_tool", args).await
    }
}

/// 一个已登记的世界绑定（P2：世界 → run 指向；会话级授权分区随 P3 落地）。
/// 工厂模型指纹（SW-08 切片一）随 bind 结果（§3.2「绑定结果额外记录」）返回；
/// 运行前对齐（#749 运行控制）落地时据此比对。
#[derive(Debug, Clone)]
struct BindRecord {
    run_id: Option<String>,
    /// §3.2 工厂模型指纹记录（SW-08 切片一；D-163 世界列表消费）。
    factory_model: Option<Value>,
}

/// play/pause 幂等登记表类型（`(world_id, request_id)` → (已提交分钟, 原响应)）。
type PlayReplayMap = Arc<Mutex<BTreeMap<(String, String), (u64, Value)>>>;

/// 世界层幂等登记：同 `(world_id, idempotency_key)` 的 Execute 重放返回原执行记录。
#[derive(Debug, Clone)]
struct ExecRecord {
    execution_id: String,
    authorization_ref: String,
    tool: String,
    status: String,
    /// 发起受信执行的 MOM 案例（D-163 事项摘要回查）。
    case_id: String,
}

/// mcpmes 世界路由状态：配置、链接缓存与绑定登记。
#[derive(Clone)]
pub struct WorldMcpMesState {
    command: String,
    db: String,
    /// 已握手的读端链接；失效即替换，串行拉起。
    link: Arc<tokio::sync::Mutex<Option<Arc<McpMesLink>>>>,
    /// 受信执行端链接（P3）；与读端分缓存，进程独占。std Mutex：存取均不跨 await。
    exec_link: Arc<Mutex<Option<Arc<McpMesLink>>>>,
    binds: Arc<Mutex<BTreeMap<String, BindRecord>>>,
    /// 世界层 Execute 幂等登记。
    exec_keys: Arc<Mutex<BTreeMap<(String, String), ExecRecord>>>,
    /// MOM 引擎句柄（动作账本权威，CH-P6）；主应用装配时注入。
    engine: Option<Arc<Mutex<an_runtime::mom::Engine>>>,
    /// 运行控制状态（P1：同步有界推进；world_id → 控制）。wall-clock 节拍随 P2。
    runs: Arc<Mutex<BTreeMap<String, RunControl>>>,
    /// play/pause 幂等重放登记：(world_id, request_id) → (载荷指纹, 原响应)。
    play_replay: PlayReplayMap,
}

/// 运行控制状态（§4.6.4 状态机的 P1 子集：idle/playing/paused/error）。
#[derive(Debug, Clone)]
struct RunControl {
    status: &'static str,
    committed_minute: u64,
    ratio: u32,
    until_minute: Option<u64>,
    stop_reason: Option<&'static str>,
}

impl WorldMcpMesState {
    /// 生产构造：MOM-MCP 命令与运行库路径（`[mom] mcpmes_mcp` / `mcpmes_db`）。
    pub fn with_config(command: impl Into<String>, db: impl Into<String>) -> Self {
        Self {
            command: command.into(),
            db: db.into(),
            link: Arc::new(tokio::sync::Mutex::new(None)),
            exec_link: Arc::new(Mutex::new(None)),
            binds: Arc::new(Mutex::new(BTreeMap::new())),
            exec_keys: Arc::new(Mutex::new(BTreeMap::new())),
            engine: None,
            runs: Arc::new(Mutex::new(BTreeMap::new())),
            play_replay: Arc::new(Mutex::new(BTreeMap::new())),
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
            exec_link: Arc::new(Mutex::new(None)),
            binds: Arc::new(Mutex::new(BTreeMap::new())),
            exec_keys: Arc::new(Mutex::new(BTreeMap::new())),
            engine: None,
            runs: Arc::new(Mutex::new(BTreeMap::new())),
            play_replay: Arc::new(Mutex::new(BTreeMap::new())),
        }
    }

    /// 链式注入 MOM 引擎句柄（主应用装配；P3 Execute 写动作账本必需）。
    pub fn with_engine(mut self, engine: Arc<Mutex<an_runtime::mom::Engine>>) -> Self {
        self.engine = Some(engine);
        self
    }

    /// 链式注入受信执行端链接（测试）。
    #[doc(hidden)]
    pub fn with_exec_link(self, link: Arc<McpMesLink>) -> Self {
        if let Ok(mut guard) = self.exec_link.lock() {
            *guard = Some(link);
        }
        self
    }

    /// 取可用链接：缓存存活则复用；否则按配置拉起（`mcpmes_db` 未配置 → 世界不可用）。
    async fn ensure_link(&self) -> Result<Arc<McpMesLink>, McpMesError> {
        if let Some(link) = cached_healthy(&self.link).await {
            return Ok(link);
        }
        let link = Self::spawn_configured(&self.command, &self.db, false).await?;
        *self.link.lock().await = Some(link.clone());
        Ok(link)
    }

    /// 取受信执行端链接（P3；同 ensure_link 的门控）。并发首个 Execute 理论上可各自
    /// 拉起一个执行端进程，缓存保留一个，其余随其链接释放结束（kill_on_drop）；
    /// MOM-MCP 以 SQLite 事务串行化同一运行库的写入。
    async fn ensure_exec_link(&self) -> Result<Arc<McpMesLink>, McpMesError> {
        if let Ok(guard) = self.exec_link.lock() {
            if let Some(link) = guard.as_ref().filter(|l| l.healthy()) {
                return Ok(link.clone());
            }
        }
        let link = Self::spawn_configured(&self.command, &self.db, true).await?;
        if let Ok(mut guard) = self.exec_link.lock() {
            *guard = Some(link.clone());
        }
        Ok(link)
    }

    /// spawn 门控：运行库未配置 → 世界不可用；命令未配置 → 来源不可用。
    async fn spawn_configured(
        command: &str,
        db: &str,
        execute: bool,
    ) -> Result<Arc<McpMesLink>, McpMesError> {
        if db.trim().is_empty() {
            return Err(McpMesError::WorldUnavailable(
                "[mom] mcpmes_db 未配置，无法连接 Mock MES".into(),
            ));
        }
        if command.trim().is_empty() {
            return Err(McpMesError::SourceUnavailable(
                "[mom] mcpmes_mcp 未配置".into(),
            ));
        }
        if execute {
            McpMesLink::spawn_execute(command.trim(), db.trim()).await
        } else {
            McpMesLink::spawn(command.trim(), db.trim()).await
        }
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
            if let Ok(mut guard) = self.exec_link.lock() {
                *guard = None;
            }
        }
    }

    /// D-163 世界列表条目（切片一：mcpmes 绑定世界；#799 冻结口径）。
    pub fn directory_entries(&self) -> Vec<Value> {
        let binds = match self.binds.lock() {
            Ok(binds) => binds,
            Err(_) => return Vec::new(),
        };
        binds
            .iter()
            .map(|(world_id, record)| {
                json!({
                    "world_id": world_id,
                    "label": "Mock MES 模拟世界",
                    "backend": BACKEND,
                    "provenance": "simulated",
                    "access_mode": "writable",
                    "factory_model": record.factory_model.clone().unwrap_or(Value::Null),
                    "run": match &record.run_id {
                        Some(run_id) => json!({
                            "run_id": run_id,
                            "status": Value::Null,
                            "committed_minute": Value::Null,
                        }),
                        None => Value::Null,
                    },
                })
            })
            .collect()
    }

    /// D-163 世界事项卡摘要（切片一：mcpmes——经本世界受信 Execute 过的案例，
    /// 摘要取 MOM 引擎既有读模型 `desk_view`；#799 冻结口径）。
    pub fn world_cases(&self, world_id: &str) -> Vec<Value> {
        let Ok(binds) = self.binds.lock() else {
            return Vec::new();
        };
        if !binds.contains_key(world_id) {
            // 未绑定的 world_id：空列表，不报错、不推断存在性。
            return Vec::new();
        }
        drop(binds);
        let case_ids: Vec<String> = match self.exec_keys.lock() {
            Ok(exec_keys) => exec_keys
                .iter()
                .filter(|((world, _), _)| world == world_id)
                .map(|((_, _), record)| record.case_id.clone())
                .collect::<std::collections::BTreeSet<_>>()
                .into_iter()
                .collect(),
            Err(_) => Vec::new(),
        };
        let Some(engine) = self.engine.as_ref().and_then(|e| e.lock().ok()) else {
            return Vec::new();
        };
        let Ok(view) = an_runtime::mom::ops_view::desk_view(&engine) else {
            return Vec::new();
        };
        drop(engine);
        case_ids
            .iter()
            .filter_map(|case_id| {
                view.rows
                    .iter()
                    .find(|row| &row.case_id == case_id)
                    .map(|row| {
                        json!({
                            "case_id": row.case_id,
                            "world_id": world_id,
                            "title": row.title,
                            "stage": row.stage,
                            "owner": row.owner,
                            "expires_in_minutes": row.deadline_minutes_left,
                            "impact": Value::Null,
                            "next_step": Value::Null,
                            "resource_gaps": [],
                        })
                    })
            })
            .collect()
    }
}

/// 缓存里仍存活的链接。
async fn cached_healthy(
    cache: &tokio::sync::Mutex<Option<Arc<McpMesLink>>>,
) -> Option<Arc<McpMesLink>> {
    let guard = cache.lock().await;
    guard.as_ref().filter(|l| l.healthy()).cloned()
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
    /// §3.2 工厂模型指纹记录（无 run 绑定时为 null）。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub factory_model: Option<Value>,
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
    // SW-08 切片一（#762）：经受信执行端读取工厂模型指纹（§3.2；锚点行为——指纹只在
    // 受信端 get_run/open_scenario 返回）。受信通道不可用或来源未提供指纹时按 §3.2
    // 降级为"指纹缺失"（运行前对齐在指纹就绪前以场景编号+版本比对）；bind 不因此失败。
    let factory_model = if run_id.is_some() {
        Some(read_factory_model(&state, &run_id.clone().unwrap()).await)
    } else {
        None
    };
    state.binds.lock().ok().and_then(|mut binds| {
        binds.insert(
            world_id.clone(),
            BindRecord {
                run_id: run_id.clone(),
                factory_model: factory_model.clone(),
            },
        )
    });
    Ok(Json(BindResult {
        world_id,
        mode: MODE,
        backend: BACKEND,
        protocol_version: PROTOCOL_VERSION,
        run_id,
        factory_model,
    }))
}

/// 经受信执行端 `get_run` 读取工厂模型记录（§3.2）：场景编号/版本必落；来源带
/// `scenario_fingerprint` 时记录之。尽力而为：受信通道不可用、来源未提供指纹或来源
/// 拒绝时降级为 `fingerprint_missing=true`（bind 不因指纹失败）。
async fn read_factory_model(state: &WorldMcpMesState, run_id: &str) -> Value {
    let missing = |scenario: Value, version: Value, settings: Value| {
        json!({
            "scenario_id": scenario,
            "version": version,
            "settings_version": settings,
            "scenario_fingerprint": Value::Null,
            "fingerprint_missing": true,
        })
    };
    let Ok(link) = state.ensure_exec_link().await else {
        return missing(Value::Null, Value::Null, Value::Null);
    };
    let Ok(run) = link.get_run(run_id).await else {
        state
            .drop_link_on_transport_failure(&McpMesError::SourceUnavailable(
                "factory fingerprint read".into(),
            ))
            .await;
        return missing(Value::Null, Value::Null, Value::Null);
    };
    let fingerprint = run["scenario_fingerprint"].as_str().map(String::from);
    json!({
        "scenario_id": run["scenario_id"],
        "version": run["version"],
        "settings_version": run.get("settings_version").cloned().unwrap_or(Value::Null),
        "scenario_fingerprint": fingerprint.clone().map(Value::String).unwrap_or(Value::Null),
        "fingerprint_missing": fingerprint.is_none(),
    })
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

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ExecuteBody {
    world_id: String,
    /// MOM 案例（动作账本权威）；须已有该案例卡对 `production` scope 的批准。
    case_id: String,
    /// 方案修订；缺省取引擎当前修订。
    #[serde(default)]
    plan_revision: Option<u64>,
    /// 批准作用域；外部世界写唯一开放 `production`（复用案例卡批准语义）。
    scope: String,
    /// MOM-MCP 写工具名（如 `create_work_order`）。
    tool: String,
    /// 业务参数对象；宿主注入 `idempotency_key`（MOM-MCP 契约：幂等键在业务参数内）。
    arguments: Value,
    /// 调用方一次执行意图的幂等键（世界层去重 + MOM-MCP run 级幂等）。
    idempotency_key: String,
    #[serde(default)]
    request_id: Option<String>,
}

fn engine_lock<'a>(
    state: &'a WorldMcpMesState,
    request_id: Option<&str>,
) -> Result<std::sync::MutexGuard<'a, an_runtime::mom::Engine>, ApiError> {
    state
        .engine
        .as_ref()
        .and_then(|e| e.lock().ok())
        .ok_or_else(|| {
            err(
                axum::http::StatusCode::SERVICE_UNAVAILABLE,
                "WORLD_UNAVAILABLE",
                "mcpmes 世界未接入 MOM 引擎（装配缺 with_engine）",
                request_id,
            )
        })
}

/// P3 受信 Execute：案例卡批准 → 宿主校验批准 → 以 `authorization_ref`（批准关联串）+
/// 幂等键经受信执行端调用 MOM-MCP 写工具 → 回执写回 MOM 动作账本（#683 三点确认）。
///
/// 顺序（WORLD_ADAPTER §4.4）：登记动作（引擎持久提交）先于来源发送；来源确定拒绝记
/// FAILED（无业务副作用）；传输不确定记 UNKNOWN（可能已送达，待对账）。本入口为服务端
/// 可信面，不进 Agent 工具面（P4 收敛）；身份与撤权契约随 P5（第 4 线配合）。
async fn execute(
    State(state): State<WorldMcpMesState>,
    Json(body): Json<ExecuteBody>,
) -> Result<Json<Value>, ApiError> {
    use an_runtime::mom::external;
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
    if body.scope != external::EXTERNAL_SCOPE {
        return Err(err(
            axum::http::StatusCode::BAD_REQUEST,
            "INVALID_ARGUMENT",
            format!("外部世界写仅接受 {} scope", external::EXTERNAL_SCOPE),
            request_id,
        ));
    }
    if body.tool.trim().is_empty() || body.idempotency_key.trim().is_empty() {
        return Err(err(
            axum::http::StatusCode::BAD_REQUEST,
            "INVALID_ARGUMENT",
            "tool 与 idempotency_key 不得为空",
            request_id,
        ));
    }
    if !body.arguments.is_object() {
        return Err(err(
            axum::http::StatusCode::BAD_REQUEST,
            "INVALID_ARGUMENT",
            "arguments 必须是对象",
            request_id,
        ));
    }
    // 修订号解析（引擎短临界区）：body 缺省取案例当前修订；世界层幂等与批准关联共用。
    let revision = match body.plan_revision {
        Some(revision) => revision,
        None => {
            let engine = engine_lock(&state, request_id)?;
            engine
                .case(&body.case_id)
                .map_err(|e| {
                    err(
                        axum::http::StatusCode::BAD_REQUEST,
                        "INVALID_ARGUMENT",
                        format!("未知案例：{e}"),
                        request_id,
                    )
                })?
                .plan_revision
        }
    };
    let expected_ref = external::authorization_ref(&body.case_id, revision, &body.scope);
    // 世界层幂等查询（引擎锁外）：同键同载荷重放返回原执行；同键换批准关联/换工具为冲突。
    {
        let exec_keys = state
            .exec_keys
            .lock()
            .map_err(|_| lock_poisoned(request_id))?;
        if let Some(record) = exec_keys.get(&(body.world_id.clone(), body.idempotency_key.clone()))
        {
            if record.authorization_ref != expected_ref || record.tool != body.tool {
                return Err(err(
                    axum::http::StatusCode::CONFLICT,
                    "IDEMPOTENCY_CONFLICT",
                    "同幂等键对应不同批准关联或工具；按原请求找回执行",
                    request_id,
                ));
            }
            return Ok(Json(json!({
                "protocol_version": PROTOCOL_VERSION,
                "request_id": request_id,
                "world_id": body.world_id,
                "execution_id": record.execution_id,
                "action_key": format!(
                    "{}:{}:{}:{}",
                    body.case_id, revision, body.scope, body.tool
                ),
                "status": record.status,
                "already": true,
                "provenance": PROVENANCE,
            })));
        }
    }
    // 批准校验（引擎只读）与动作登记（发送前持久登记）。
    if let Err(error) = engine_lock(&state, request_id)?.external_write_approved(
        &body.case_id,
        revision,
        &body.scope,
    ) {
        let message = error.to_string();
        let (status, code) = if message.contains("unknown case") {
            (axum::http::StatusCode::BAD_REQUEST, "INVALID_ARGUMENT")
        } else {
            (axum::http::StatusCode::CONFLICT, "APPROVAL_INVALID")
        };
        return Err(err(status, code, message, request_id));
    }
    let auth_ref = external::authorization_ref(&body.case_id, revision, &body.scope);
    let action_key = {
        let mut engine = engine_lock(&state, request_id)?;
        engine
            .external_begin_write(&body.case_id, revision, &body.scope, body.tool.trim())
            .map_err(|e| {
                err(
                    axum::http::StatusCode::CONFLICT,
                    "APPROVAL_INVALID",
                    format!("动作登记被拒：{e}"),
                    request_id,
                )
            })?
    };
    let execution_id = format!("exec-{}", an_core::new_id("e"));
    // 受信执行端调用（引擎锁外；超时与清理同读端）。拉起失败发生在发送前：确定没有
    // 业务副作用，动作记 FAILED（§5 rejected），不保留无回执的已受理动作。
    let link = match state.ensure_exec_link().await {
        Ok(link) => link,
        Err(e) => {
            if let Some(engine) = &state.engine {
                let reason = e.to_string();
                let _ = engine.lock().ok().map(|mut en| {
                    en.external_record_receipt(
                        &body.case_id,
                        revision,
                        &body.scope,
                        body.tool.trim(),
                        &json!({"ok": false, "code": "EXEC_CHANNEL_UNAVAILABLE", "field": reason}),
                    )
                });
            }
            return Err(map_source_error(e, request_id));
        }
    };
    let mut arguments = body.arguments.clone();
    arguments["idempotency_key"] = json!(body.idempotency_key);
    let receipt = link
        .call_business_authorized(&run_id, body.tool.trim(), arguments, &auth_ref)
        .await;
    let engine = state.engine.clone();
    match receipt {
        // call_gateway 只在 ok:true 信封时返回 Ok；此处即为成功受理回执。
        Ok(value) => {
            if let Some(engine) = &engine {
                let _ = engine.lock().ok().map(|mut e| {
                    e.external_record_receipt(
                        &body.case_id,
                        revision,
                        &body.scope,
                        body.tool.trim(),
                        &value,
                    )
                });
            }
            let echoed = value["authorization_ref"]
                .as_str()
                .unwrap_or(&auth_ref)
                .to_string();
            register_exec(
                &state,
                &body,
                &execution_id,
                &auth_ref,
                "accepted",
                request_id,
            )?;
            Ok(Json(json!({
                "protocol_version": PROTOCOL_VERSION,
                "request_id": request_id,
                "world_id": body.world_id,
                "execution_id": execution_id,
                "action_key": action_key,
                "status": "accepted",
                "authorization_ref": echoed,
                "already": false,
                "provenance": PROVENANCE,
            })))
        }
        Err(McpMesError::Rejected { code, field }) => {
            // 来源确定拒绝（call_gateway 已把 ok:false 信封归一为 Rejected）：无业务
            // 副作用，动作记 FAILED（§5 rejected）。
            if let Some(engine) = &engine {
                let _ = engine.lock().ok().map(|mut e| {
                    e.external_record_receipt(
                        &body.case_id,
                        revision,
                        &body.scope,
                        body.tool.trim(),
                        &json!({"ok": false, "code": code, "field": field}),
                    )
                });
            }
            match code.as_str() {
                "IDEMPOTENCY_CONFLICT" => Err(err(
                    axum::http::StatusCode::CONFLICT,
                    "IDEMPOTENCY_CONFLICT",
                    "MOM-MCP 拒绝：同 run+幂等键须沿用原批准关联",
                    request_id,
                )),
                "UNKNOWN_TOOL" | "TOOL_UNAVAILABLE" => Err(err(
                    axum::http::StatusCode::BAD_REQUEST,
                    "UNSUPPORTED_CAPABILITY",
                    format!("来源不提供写工具（{code} / {field}）"),
                    request_id,
                )),
                other => Err(err(
                    axum::http::StatusCode::CONFLICT,
                    "PRECONDITION_FAILED",
                    format!("来源拒绝（{other}），动作已记 FAILED"),
                    request_id,
                )),
            }
        }
        Err(e) => {
            // 发送后传输不确定：写可能已送达，动作记 UNKNOWN 待对账；世界层不登记
            // 幂等键（调用方可重试；MOM-MCP 按幂等键去重）。
            if let Some(engine) = &engine {
                let reason = e.to_string();
                let _ = engine.lock().ok().map(|mut en| {
                    en.external_record_receipt(
                        &body.case_id,
                        revision,
                        &body.scope,
                        body.tool.trim(),
                        &json!({"unknown": true, "reason": reason}),
                    )
                });
            }
            state.drop_link_on_transport_failure(&e).await;
            Err(map_source_error(e, request_id))
        }
    }
}

fn register_exec(
    state: &WorldMcpMesState,
    body: &ExecuteBody,
    execution_id: &str,
    auth_ref: &str,
    status: &str,
    request_id: Option<&str>,
) -> Result<(), ApiError> {
    let mut exec_keys = state
        .exec_keys
        .lock()
        .map_err(|_| lock_poisoned(request_id))?;
    exec_keys.insert(
        (body.world_id.clone(), body.idempotency_key.clone()),
        ExecRecord {
            execution_id: execution_id.to_string(),
            authorization_ref: auth_ref.to_string(),
            tool: body.tool.clone(),
            status: status.to_string(),
            case_id: body.case_id.clone(),
        },
    );
    Ok(())
}

fn lock_poisoned(request_id: Option<&str>) -> ApiError {
    err(
        axum::http::StatusCode::SERVICE_UNAVAILABLE,
        "WORLD_UNAVAILABLE",
        "世界状态不可用（锁中毒）",
        request_id,
    )
}

/// 健康探测（契约 K4）：不回显命令路径与运行库路径（服务端配置不外泄）。
async fn health(State(state): State<WorldMcpMesState>) -> Json<Value> {
    Json(json!({
        "ok": !state.command.trim().is_empty(),
        "db_configured": !state.db.trim().is_empty(),
        "mode": MODE,
        "backend": BACKEND,
        "probe": "GET /api/world/mcpmes/health",
        "note": "S1-a/P3：Observe 与受信 Execute 已挂载",
    }))
}

// ---------------------------------------------------------------------------
// 运行控制（S1-d P1，#749；§4.6.3/4.6.4/4.6.5）：play/pause/status 与每分钟提交单元
// ---------------------------------------------------------------------------

/// P1 有界推进上限：单次 play 无 until_minute 时最多推进的分钟数（防长循环）。
/// §4.6.5 的节拍（wall-clock 节奏、不补跑不累积）随 P2。
const MAX_ADVANCE_MINUTES: u64 = 60;

#[derive(Debug, Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
struct RunControlBody {
    world_id: String,
    /// 发起时看到的已提交虚拟分钟；不一致返回 PRECONDITION_FAILED（防双窗口覆盖）。
    expected_minute: u64,
    /// 幂等键；同键同载荷返回原响应，同键异载荷返回 IDEMPOTENCY_CONFLICT。
    request_id: String,
    #[serde(default)]
    ratio: Option<u32>,
    /// 有界推进终点（P1 必填；无界持续运行随 P2 节拍）。
    #[serde(default)]
    until_minute: Option<u64>,
}

#[derive(Debug, Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
struct PauseBody {
    world_id: String,
    expected_minute: u64,
    request_id: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RunStatusQuery {
    world_id: String,
}

fn payload_fingerprint(v: &Value) -> u64 {
    // 稳定指纹：排序键序列化后按字节折叠（仅用于幂等比较，不作安全用途）。
    let s = serde_json::to_string(v).unwrap_or_default();
    s.bytes().fold(0xcbf29ce484222325u64, |acc, b| {
        (acc ^ u64::from(b)).wrapping_mul(0x100000001b3)
    })
}

/// play/pause 共用的幂等重放：同 (world, request_id) 同载荷返回原响应；异载荷冲突。
fn replay_or_conflict(
    state: &WorldMcpMesState,
    world_id: &str,
    request_id: &str,
    fingerprint: u64,
) -> Option<Result<Json<Value>, ApiError>> {
    let replay = state.play_replay.lock().ok()?;
    match replay.get(&(world_id.to_string(), request_id.to_string())) {
        Some((seen, result)) if *seen == fingerprint => Some(Ok(Json(result.clone()))),
        Some(_) => Some(Err(err(
            axum::http::StatusCode::CONFLICT,
            "IDEMPOTENCY_CONFLICT",
            format!("同 request_id 已用于不同载荷：{request_id}"),
            Some(request_id),
        ))),
        None => None,
    }
}

fn record_replay(
    state: &WorldMcpMesState,
    world_id: &str,
    request_id: &str,
    fingerprint: u64,
    response: &Value,
) {
    if let Ok(mut replay) = state.play_replay.lock() {
        replay.insert(
            (world_id.to_string(), request_id.to_string()),
            (fingerprint, response.clone()),
        );
    }
}

/// 每分钟提交单元（§4.6.5 第 1～3 步）：advance_to(t) → 事件续读到空页 → 引擎一个
/// 持久事务记录事件（event_id 去重）并写三水位；响应按 §4.6.3 公共字段。
async fn commit_one_minute(
    state: &WorldMcpMesState,
    world_id: &str,
    run_id: &str,
    target: u64,
    prev_event_cursor: u64,
    request_id: Option<&str>,
) -> Result<(u64, u64), ApiError> {
    let link = state
        .ensure_exec_link()
        .await
        .map_err(|e| map_source_error(e, request_id))?;
    let receipt = match link.advance_to(run_id, target).await {
        Ok(receipt) => receipt,
        Err(e) => {
            state.drop_link_on_transport_failure(&e).await;
            return Err(map_source_error(e, request_id));
        }
    };
    if receipt["ok"] != json!(true) {
        return Err(err(
            axum::http::StatusCode::BAD_REQUEST,
            "INVALID_ARGUMENT",
            format!("advance_to({target}) 被来源拒绝：{receipt}"),
            request_id,
        ));
    }
    let committed = receipt["committed_minute"].as_u64().unwrap_or(target);
    let business_cursor = receipt["business_cursor"].as_u64().unwrap_or(0);
    // 事件续读到空页；src_seq 用流中绝对位置（1 基，跨页稳定），event_id 由其派生。
    let mut cursor = prev_event_cursor;
    let mut inputs = Vec::new();
    loop {
        let page = match link.read_events_page(run_id, cursor, 100).await {
            Ok(page) => page,
            Err(e) => {
                state.drop_link_on_transport_failure(&e).await;
                return Err(map_source_error(e, request_id));
            }
        };
        let page_events = page["events"].as_array().cloned().unwrap_or_default();
        if page_events.is_empty() {
            break;
        }
        for e in &page_events {
            let pos = cursor + 1 + inputs.len() as u64;
            inputs.push(an_runtime::mom::WorldEventInput {
                src_seq: pos,
                event_id: format!("evt-{pos}"),
                minute: e["minute"].as_u64().unwrap_or(target),
                kind: e["kind"]
                    .as_str()
                    .or(e["event"].as_str())
                    .unwrap_or("unknown")
                    .to_string(),
                body: e.clone(),
            });
        }
        cursor += page_events.len() as u64;
        let next = page.get("next_cursor");
        if next.is_none() || next == Some(&Value::Null) {
            break;
        }
    }
    let new_cursor = cursor.max(prev_event_cursor);
    match &state.engine {
        Some(engine) => {
            let mut e = engine.lock().map_err(|_| lock_poisoned(request_id))?;
            e.world_commit_minute(
                run_id,
                world_id,
                &an_runtime::mom::WorldRunWatermarks {
                    committed_minute: committed,
                    event_cursor: new_cursor,
                    business_cursor,
                },
                &inputs,
            )
            .map_err(|e| {
                err(
                    axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                    "WORLD_LEDGER_WRITE_FAILED",
                    format!("世界账本落库失败：{e}"),
                    request_id,
                )
            })?;
        }
        None => {
            return Err(err(
                axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                "WORLD_ENGINE_MISSING",
                "MOM 引擎未挂载，无法落世界事件账本",
                request_id,
            ));
        }
    }
    Ok((committed, new_cursor))
}

async fn play_run(
    State(state): State<WorldMcpMesState>,
    Json(body): Json<RunControlBody>,
) -> Result<Json<Value>, ApiError> {
    let request_id = body.request_id.as_str();
    let mut canonical = serde_json::to_value(&body).unwrap_or(Value::Null);
    canonical["request_id"] = Value::Null;
    let fingerprint = payload_fingerprint(&canonical);
    if let Some(replay) = replay_or_conflict(&state, &body.world_id, request_id, fingerprint) {
        return replay;
    }
    let run_id = {
        let binds = state
            .binds
            .lock()
            .map_err(|_| lock_poisoned(Some(request_id)))?;
        match binds.get(&body.world_id) {
            Some(record) => record.run_id.clone().ok_or_else(|| {
                err(
                    axum::http::StatusCode::BAD_REQUEST,
                    "INVALID_ARGUMENT",
                    "该世界未绑定 run，无运行可推进",
                    Some(request_id),
                )
            })?,
            None => {
                return Err(err(
                    axum::http::StatusCode::BAD_REQUEST,
                    "INVALID_ARGUMENT",
                    format!("未知世界：{}", body.world_id),
                    Some(request_id),
                ));
            }
        }
    };
    let until = body.until_minute.ok_or_else(|| {
        err(
            axum::http::StatusCode::BAD_REQUEST,
            "INVALID_ARGUMENT",
            "P1 运行控制只支持有界推进：until_minute 必填（无界持续运行随 P2 节拍）",
            Some(request_id),
        )
    })?;
    // 校验与状态变更收敛在同一作用域（guard 不跨 await）。
    let start_minute = {
        let mut runs = state
            .runs
            .lock()
            .map_err(|_| lock_poisoned(Some(request_id)))?;
        let control = runs.entry(body.world_id.clone()).or_insert(RunControl {
            status: "idle",
            committed_minute: 0,
            ratio: 60,
            until_minute: None,
            stop_reason: None,
        });
        if control.status == "playing" {
            return Err(err(
                axum::http::StatusCode::CONFLICT,
                "INVALID_ARGUMENT",
                "运行已在推进中；先 pause 再调整（P1 简化）",
                Some(request_id),
            ));
        }
        if body.expected_minute != control.committed_minute {
            return Err(err(
                axum::http::StatusCode::CONFLICT,
                "PRECONDITION_FAILED",
                format!(
                    "expected_minute 与已提交分钟不一致（{} ≠ {}）",
                    body.expected_minute, control.committed_minute
                ),
                Some(request_id),
            ));
        }
        let ratio = body.ratio.unwrap_or(control.ratio);
        if ![1u32, 5, 15, 30, 60].contains(&ratio) {
            return Err(err(
                axum::http::StatusCode::BAD_REQUEST,
                "INVALID_ARGUMENT",
                format!("ratio 仅允许 1/5/15/30/60：{ratio}"),
                Some(request_id),
            ));
        }
        control.status = "playing";
        control.ratio = ratio;
        control.until_minute = Some(until);
        control.committed_minute
    };
    // 推进循环（同步有界）：idle/paused → playing →（到 until_minute）paused。
    let upper = until.min(start_minute + MAX_ADVANCE_MINUTES);
    let mut committed = start_minute;
    let mut cursor = 0u64;
    // 引擎锁只在同步读取水位时持有（guard 在本块结束即释放，不跨 await）。
    if let Some(engine) = state.engine.as_ref().and_then(|e| e.lock().ok()) {
        if let Ok(Some(w)) = engine.world_watermarks(&run_id) {
            committed = w.committed_minute;
            cursor = w.event_cursor;
        }
    }
    let mut recorded = 0u64;
    for t in (committed + 1)..=upper {
        match commit_one_minute(&state, &body.world_id, &run_id, t, cursor, Some(request_id)).await
        {
            Ok((c, cur)) => {
                committed = c;
                cursor = cur;
                recorded += 1;
            }
            Err(api) => {
                if let Ok(mut runs) = state.runs.lock() {
                    if let Some(control) = runs.get_mut(&body.world_id) {
                        control.status = "error";
                        control.stop_reason = Some("source_error");
                    }
                }
                return Err(api);
            }
        }
    }
    let response = json!({
        "world_id": body.world_id,
        "run_id": run_id,
        "status": "paused",
        "committed_minute": committed,
        "events_recorded": recorded,
        "stop_reason": "until_reached",
        "request_id": request_id,
    });
    if let Ok(mut runs) = state.runs.lock() {
        if let Some(control) = runs.get_mut(&body.world_id) {
            control.status = "paused";
            control.committed_minute = committed;
            control.stop_reason = Some("until_reached");
        }
    }
    record_replay(&state, &body.world_id, request_id, fingerprint, &response);
    Ok(Json(response))
}

async fn pause_run(
    State(state): State<WorldMcpMesState>,
    Json(body): Json<PauseBody>,
) -> Result<Json<Value>, ApiError> {
    let request_id = body.request_id.as_str();
    let canonical = serde_json::to_value(&body).unwrap_or(Value::Null);
    let fingerprint = payload_fingerprint(&canonical);
    if let Some(replay) = replay_or_conflict(&state, &body.world_id, request_id, fingerprint) {
        return replay;
    }
    let run_id = {
        let binds = state
            .binds
            .lock()
            .map_err(|_| lock_poisoned(Some(request_id)))?;
        let record = binds.get(&body.world_id).ok_or_else(|| {
            err(
                axum::http::StatusCode::BAD_REQUEST,
                "INVALID_ARGUMENT",
                format!("未知世界：{}", body.world_id),
                Some(request_id),
            )
        })?;
        record.run_id.clone().ok_or_else(|| {
            err(
                axum::http::StatusCode::BAD_REQUEST,
                "INVALID_ARGUMENT",
                "该世界未绑定 run",
                Some(request_id),
            )
        })?
    };
    let mut runs = state
        .runs
        .lock()
        .map_err(|_| lock_poisoned(Some(request_id)))?;
    let control = runs.entry(body.world_id.clone()).or_insert(RunControl {
        status: "idle",
        committed_minute: 0,
        ratio: 60,
        until_minute: None,
        stop_reason: None,
    });
    if body.expected_minute != control.committed_minute {
        return Err(err(
            axum::http::StatusCode::CONFLICT,
            "PRECONDITION_FAILED",
            format!(
                "expected_minute 与已提交分钟不一致（{} ≠ {}）",
                body.expected_minute, control.committed_minute
            ),
            Some(request_id),
        ));
    }
    control.status = "paused";
    control.stop_reason = Some("user_paused");
    let response = json!({
        "world_id": body.world_id,
        "run_id": run_id,
        "status": "paused",
        "committed_minute": control.committed_minute,
        "stop_reason": "user_paused",
        "request_id": request_id,
    });
    drop(runs);
    record_replay(&state, &body.world_id, request_id, fingerprint, &response);
    Ok(Json(response))
}

async fn run_status(
    State(state): State<WorldMcpMesState>,
    axum::extract::Query(query): axum::extract::Query<RunStatusQuery>,
) -> Result<Json<Value>, ApiError> {
    let binds = state.binds.lock().map_err(|_| lock_poisoned(None))?;
    let record = binds.get(&query.world_id).ok_or_else(|| {
        err(
            axum::http::StatusCode::BAD_REQUEST,
            "INVALID_ARGUMENT",
            format!("未知世界：{}", query.world_id),
            None,
        )
    })?;
    let run_id = record.run_id.clone().unwrap_or_default();
    drop(binds);
    let control = state
        .runs
        .lock()
        .ok()
        .and_then(|runs| runs.get(&query.world_id).cloned());
    let (status, committed_minute, ratio, until_minute, stop_reason) = match control {
        Some(c) => (
            c.status,
            c.committed_minute,
            c.ratio,
            c.until_minute,
            c.stop_reason,
        ),
        None => ("idle", 0, 60, None, None),
    };
    Ok(Json(json!({
        "world_id": query.world_id,
        "run_id": run_id,
        "phase": "live",
        "status": status,
        "committed_minute": committed_minute,
        "ratio": ratio,
        "until_minute": until_minute,
        "stop_reason": stop_reason,
    })))
}

pub fn router(state: WorldMcpMesState) -> Router {
    Router::new()
        .route(&format!("/api/world/{BACKEND}/bind"), post(bind_world))
        .route(&format!("/api/world/{BACKEND}/observe"), post(observe))
        .route(&format!("/api/world/{BACKEND}/execute"), post(execute))
        .route(&format!("/api/world/{BACKEND}/run/play"), post(play_run))
        .route(&format!("/api/world/{BACKEND}/run/pause"), post(pause_run))
        .route(&format!("/api/world/{BACKEND}/run"), get(run_status))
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
            factory_model: None,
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
