//! HTTP API 定义（main.rs 和集成测试共用）。
//!
//! | 方法 | 路径 | 说明 |
//! |------|------|------|
//! | GET  | /api/health | LLM 连通性、模型列表、Agent 状态 |
//! | GET  | /api/agents | Agent 能力卡片 |
//! | GET/POST | /api/conversations | 会话列表 / 新建会话 |
//! | GET/POST | /api/conversations/{id}/messages | 消息列表 / 发送消息 |
//! | GET  | /api/tasks?conversation_id= | 任务列表 |
//! | GET  | /api/tasks/{id}?after= | 任务详情；`after` 为事件 id 时只返回它之后的新事件 |
//! | POST | /api/tasks/{id}/cancel、/approve、/review-verdict | 取消 / 人工批准 / 审查验收 |
//! | POST | /api/feedback | 记下一次派发纠错 |
//! | GET  | /api/route-logs?limit= | 路由日志 |
//! | GET  | /api/events?conversation_id= | SSE 事件流 |
//! | GET  | /api/nodes | 局域网发现的节点 + 已配对节点 |
//! | POST | /api/nodes/pair | 配对节点 `{"address", "code"}` |
//! | DELETE | /api/nodes/{id} | 解除配对 |
//! | GET  | /api/diagnostics | 诊断：最近的问题、按错误码统计、agent 与节点状态 |
//! | GET/POST | /api/admission/... | agent 准入（E3，开启 `[admission]` 时才有，见 `admission_api`） |
//! | GET/POST | /api/introspection/... | 业务内省（见 `introspection_api`） |
//! | POST/GET | /api/desktop/v1/... | AI Desktop 扩展（B1 受理；B2 游标 SSE；B3 关联/配置，见 `desktop_api`） |

pub mod admission_api;
pub mod authz;
pub mod desktop_api;
pub mod host_guard;
pub mod human_session;
pub mod identity;
pub mod introspection_api;
pub mod mom;
pub mod mom_des_connector;
pub mod mom_ops;
pub mod mom_relos;
pub mod mom_sim;
pub mod mom_world_des;
pub mod mom_world_descriptors;
pub mod mom_world_directory;
pub mod mom_world_mcpmes;
pub mod mom_world_mock;
pub mod mom_world_prod;

use std::convert::Infallible;
use std::sync::Arc;
use std::time::Duration;

use an_core::{Conversation, TaskEvent, TaskRecord};
use an_runtime::Runtime;
use axum::extract::{Path, Query, Request, State};
use axum::http::StatusCode;
use axum::middleware::{self, Next};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Extension, Json, Router};
use futures::Stream;
use serde::{Deserialize, Serialize};
use serde_json::json;
use tokio_stream::wrappers::BroadcastStream;
use tokio_stream::StreamExt;

type AppState = Arc<Runtime>;

/// 统一错误响应：`{"error": "..."}`
pub struct AppError(pub StatusCode, pub String);

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        (self.0, Json(json!({ "error": self.1 }))).into_response()
    }
}

impl From<anyhow::Error> for AppError {
    fn from(e: anyhow::Error) -> Self {
        AppError(StatusCode::INTERNAL_SERVER_ERROR, format!("{e:#}"))
    }
}

fn not_found(what: &str) -> AppError {
    AppError(StatusCode::NOT_FOUND, format!("{what}不存在"))
}

type ApiResult<T> = Result<Json<T>, AppError>;

/// 构建 API 路由（兼容入口：临时人凭证门，配对码与会话只在内存、不落盘；测试用）
pub fn api(rt: AppState) -> Router {
    api_with_gate(rt).0
}

/// 构建 API 路由并返回人凭证门（#742 S4a：批准类接口只认人的浏览器会话凭证）。
/// 门持久化到数据库同目录（`access_code.hash`，只存 argon2id 哈希）；
/// 首启生成的配对码明码经 `gate.take_fresh_code()` 取一次（调用方负责打印给本人）。
pub fn api_with_gate(rt: AppState) -> (Router, Arc<human_session::HumanGate>) {
    // 身份层（#397 P2/S1）：全路由统一解析身份并注入 extensions；
    // 夹具头仅在 test_fixtures 开启时生效，生产模式不采信（identity 模块注释）。
    let test_fixtures = rt.config.desktop.test_fixtures;
    // #596 U-01：演示种子只在夹具模式存在；生产模式清掉旧库里固定 id 的种子（不动其他消息）
    let seeded = if test_fixtures {
        rt.store.seed_desktop_assistant_fixture()
    } else {
        rt.store.purge_desktop_assistant_seed().map(|_| ())
    };
    if let Err(e) = seeded {
        tracing::warn!("助理消息种子初始化/清理失败: {e:#}");
    }
    // #596 U-01 补充：SMT-03 证据与 alice/carol 授权种子同样按开关处理（失败只记警告，不阻止启动）
    let ev_seeded = if test_fixtures {
        rt.store.ensure_desktop_evidence_fixtures()
    } else {
        rt.store.purge_desktop_evidence_seed().map(|_| ())
    };
    if let Err(e) = ev_seeded {
        tracing::warn!("证据种子初始化/清理失败: {e:#}");
    }
    // S4a 人凭证门：哈希文件与数据库同目录；打开失败退回临时门并告警（不挡启动）
    let db_dir = std::path::Path::new(&rt.config.server.db_path)
        .parent()
        .map(|p| p.to_path_buf());
    let gate = match human_session::HumanGate::open(db_dir.as_deref()) {
        Ok(g) => Arc::new(g.with_config(
            rt.config.desktop.human_credential_allowed_origins.clone(),
            test_fixtures,
        )),
        Err(e) => {
            tracing::warn!(
                error = %format!("{e:#}"),
                "人凭证哈希文件打开失败，退回临时门（配对码只在内存）"
            );
            Arc::new(
                human_session::HumanGate::open(None)
                    .expect("临时门不应失败")
                    .with_config(Vec::new(), test_fixtures),
            )
        }
    };
    let router = Router::new()
        .route("/api/health", get(health))
        .route(human_session::LOGIN_PATH, post(human_session::login))
        .route(
            human_session::UNLOCK_PAGE_PATH,
            get(human_session::unlock_page),
        )
        .route("/api/agents", get(agents))
        .route("/api/agents/catalog", get(agent_catalog))
        .route("/api/agents/probe", post(probe_agent))
        .route("/api/agents/diagnose", post(diagnose_agent))
        .route("/api/agents/diagnose/preview", post(diagnose_preview))
        .route("/api/agents/diagnose/send", post(diagnose_send))
        .route("/api/agents/config", get(agent_config_view))
        .route("/api/agents/proposals", post(propose_agent_change))
        .route(
            "/api/agents/proposals/{id}/apply",
            post(apply_agent_proposal),
        )
        .route("/api/capabilities", get(capabilities))
        .route(
            "/api/conversations",
            get(list_conversations).post(create_conversation),
        )
        .route(
            "/api/conversations/{id}/messages",
            get(list_messages).post(send_message),
        )
        .route(
            "/api/conversations/{id}/agent-proposals",
            post(propose_in_conversation),
        )
        .route("/api/tasks", get(list_tasks))
        .route("/api/tasks/{id}", get(get_task))
        .route("/api/tasks/{id}/cancel", post(cancel_task))
        .route("/api/tasks/{id}/approve", post(approve_task))
        .route("/api/tasks/{id}/review-verdict", post(review_verdict))
        .route("/api/feedback", post(post_feedback))
        .route("/api/route-logs", get(route_logs))
        .route("/api/events", get(events))
        .route("/api/nodes", get(list_nodes))
        .route("/api/nodes/pair", post(pair_node))
        .route("/api/nodes/{id}", axum::routing::delete(unpair_node))
        .route("/api/diagnostics", get(diagnostics))
        .merge(admission_api::routes())
        .merge(introspection_api::routes())
        .merge(desktop_api::routes(rt.config.desktop.test_fixtures))
        .layer(middleware::from_fn(move |req: Request, next: Next| {
            identity::inject(req, next, test_fixtures)
        }))
        // S4a 人凭证闸（#742）：批准类接口只认人的浏览器会话凭证；夹具模式放行（B4）。
        // Extension 层在最外侧（先注入门实例），gate_layer 才能取到。
        .layer(middleware::from_fn(human_session::gate_layer))
        .layer(Extension(gate.clone()))
        .with_state(rt);
    (router, gate)
}

async fn capabilities(State(rt): State<AppState>) -> Json<serde_json::Value> {
    Json(json!(rt.capabilities))
}

async fn health(State(rt): State<AppState>) -> Json<serde_json::Value> {
    let cfg = rt.llm.config();
    let backends = rt.backends.status().await;
    let conv = backends.iter().find(|b| b.roles.contains(&"conversation"));
    Json(json!({
        "llm": {
            "ok": conv.is_some_and(|b| b.ok),
            "base_url": conv.map(|b| b.base_url.as_str()).unwrap_or(cfg.base_url.as_str()),
            "model": conv.map(|b| b.model.as_str()).unwrap_or(cfg.model.as_str()),
            "server_models": conv.map(|b| b.server_models.clone()).unwrap_or_default(),
            "error": conv.and_then(|b| b.error.clone()),
            "structured_mode": cfg.structured_mode,
        },
        "backends": backends,
        "agents": agent_links(&rt),
    }))
}

/// 每个 agent 的卡片，附加 `link`：绿（connected）/ 灰（configured）/ 红（unavailable）及原因
fn agent_links(rt: &Runtime) -> Vec<serde_json::Value> {
    let now = std::time::Instant::now();
    rt.registry
        .cards()
        .into_iter()
        .map(|card| {
            let state = rt.registry.links.state(&card.id);
            // 内置 agent 在进程内运行，始终可用；节点的在线状态由心跳决定；
            // ACP / CLI 由握手探测和成功调用记录决定
            let (status, reason) = match card.kind.as_str() {
                "builtin" => (
                    an_runtime::link::LinkStatus::Connected,
                    "内置，随服务运行".to_string(),
                ),
                "node" if card.enabled => (
                    an_runtime::link::LinkStatus::Connected,
                    "节点在线".to_string(),
                ),
                _ => {
                    let status = an_runtime::link::link_status(now, card.enabled, &state);
                    let reason = match status {
                        an_runtime::link::LinkStatus::Unavailable => card
                            .disabled_reason
                            .clone()
                            .unwrap_or_else(|| "未安装".into()),
                        an_runtime::link::LinkStatus::Connected => "已连通".into(),
                        an_runtime::link::LinkStatus::Configured => match &state.last_probe {
                            Some((_, Err(e))) => format!("未连通：{e}"),
                            _ => "尚未探测到连通".into(),
                        },
                    };
                    (status, reason)
                }
            };
            let mut v = serde_json::to_value(&card).unwrap_or_else(|_| json!({}));
            v["link"] = json!({ "status": status, "reason": reason });
            v
        })
        .collect()
}

async fn agents(State(rt): State<AppState>) -> Json<Vec<an_core::AgentCard>> {
    Json(rt.registry.cards())
}

/// Agent 目录（AG.1，只读）：全部预设 + 本机状态；已注册的附上与健康接口相同规则的连接状态
async fn agent_catalog(State(rt): State<AppState>) -> Json<Vec<an_core::CatalogItem>> {
    let links = agent_links(&rt);
    let mut items = rt.agent_catalog();
    for item in &mut items {
        if item.status != an_core::CatalogStatus::Registered {
            continue;
        }
        if let Some(link) = links.iter().find(|l| l["id"] == item.id.as_str()) {
            item.link_status = link["link"]["status"].as_str().map(String::from);
            item.link_reason = link["link"]["reason"].as_str().map(String::from);
        }
    }
    Json(items)
}

/// 托管配置错误 → HTTP 状态码
fn config_error(e: an_runtime::agent_config::ConfigError) -> AppError {
    use an_runtime::agent_config::ConfigError as E;
    let status = match &e {
        E::NotFound(_) => StatusCode::NOT_FOUND,
        E::BadToken => StatusCode::FORBIDDEN,
        E::Expired => StatusCode::GONE,
        E::Conflict(_) => StatusCode::CONFLICT,
        E::Invalid(_) => StatusCode::UNPROCESSABLE_ENTITY,
        E::Internal(_) => StatusCode::INTERNAL_SERVER_ERROR,
    };
    AppError(status, e.to_string())
}

/// 托管配置的概况（AG.3，只读）
async fn agent_config_view(
    State(rt): State<AppState>,
) -> Json<an_runtime::agent_config::AgentConfigView> {
    Json(rt.agent_config_view())
}

/// 提议修改 agent 配置（AG.2）：只校验、不写入；返回说明、修改前后内容和一次性确认凭证
async fn propose_agent_change(
    State(rt): State<AppState>,
    Json(change): Json<an_runtime::agent_config::ChangeRequest>,
) -> ApiResult<an_runtime::agent_config::Proposal> {
    rt.propose_agent_change(change)
        .map(Json)
        .map_err(config_error)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ApplyRequest {
    token: String,
}

/// 确认提议（AG.2）：凭证正确且未过期才写入，并立即生效
async fn apply_agent_proposal(
    State(rt): State<AppState>,
    Path(id): Path<String>,
    Json(req): Json<ApplyRequest>,
) -> ApiResult<an_runtime::agent_config::Applied> {
    rt.apply_agent_proposal(&id, &req.token)
        .await
        .map(Json)
        .map_err(config_error)
}

/// 排查（AG.5 第 1、2 层，不外发）：握手检测 + 本机体检 + 规则结论。请求体同握手检测，只接受 id
async fn diagnose_agent(
    State(rt): State<AppState>,
    Json(req): Json<ProbeRequest>,
) -> ApiResult<an_core::DiagnoseReport> {
    rt.diagnose_agent(&req.id)
        .await
        .map(Json)
        .ok_or_else(|| not_found(&format!("可排查的 ACP agent `{}`", req.id)))
}

/// 排查第 4 层的请求体：出问题的助手和帮手。多余字段直接拒绝
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DiagnosePreviewRequest {
    id: String,
    helper: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DiagnoseSendRequest {
    consent_id: String,
    consent_token: String,
}

/// 排查第 4 层的错误 → HTTP 状态码
fn diagnose_send_error(e: an_runtime::agent_diagnose::DiagnoseSendError) -> AppError {
    use an_runtime::agent_diagnose::DiagnoseSendError as E;
    let status = match &e {
        E::NotFound(_) => StatusCode::NOT_FOUND,
        E::Conflict(_) => StatusCode::CONFLICT,
        E::BadToken(_) => StatusCode::FORBIDDEN,
        E::Expired(_) => StatusCode::GONE,
        E::Timeout(_) => StatusCode::GATEWAY_TIMEOUT,
        E::Failed(_) => StatusCode::BAD_GATEWAY,
    };
    AppError(status, e.to_string())
}

/// 排查第 4 层：生成预览（将发送的完整内容、目的地和一次性同意凭证）。不发送任何东西
async fn diagnose_preview(
    State(rt): State<AppState>,
    Json(req): Json<DiagnosePreviewRequest>,
) -> ApiResult<an_core::DiagnosePreview> {
    rt.diagnose_preview(&req.id, &req.helper)
        .await
        .map(Json)
        .map_err(diagnose_send_error)
}

/// 排查第 4 层：凭同意凭证发送一次（发送服务端保存的那份内容），返回还原后的帮手回复
async fn diagnose_send(
    State(rt): State<AppState>,
    Json(req): Json<DiagnoseSendRequest>,
) -> ApiResult<an_core::DiagnoseSendResult> {
    rt.diagnose_send(&req.consent_id, &req.consent_token)
        .await
        .map(Json)
        .map_err(diagnose_send_error)
}

/// 握手检测的请求体：只接受 agent id。多余字段（例如 command）直接拒绝，不会被执行。
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ProbeRequest {
    id: String,
}

/// 握手检测（AG.1，只读）：目录内或已注册的 ACP agent；其他 id 返回 404
async fn probe_agent(
    State(rt): State<AppState>,
    Json(req): Json<ProbeRequest>,
) -> ApiResult<an_core::ProbeOutcome> {
    rt.probe_agent(&req.id)
        .await
        .map(Json)
        .ok_or_else(|| not_found(&format!("可检测的 ACP agent `{}`", req.id)))
}

#[derive(Deserialize)]
struct NewConversation {
    title: Option<String>,
}

async fn create_conversation(
    State(rt): State<AppState>,
    Extension(principal): Extension<identity::Principal>,
    body: Option<Json<NewConversation>>,
) -> ApiResult<Conversation> {
    let title = body
        .and_then(|b| b.0.title)
        .unwrap_or_else(|| "新会话".into());
    // #515 / REQ-05：会话归属随调用者（memory_scope 无头回退 LOCAL_USER，单用户行为不变）
    Ok(Json(rt.store.create_conversation_for(
        &principal.memory_scope(),
        &title,
    )?))
}

async fn list_conversations(
    State(rt): State<AppState>,
    Extension(principal): Extension<identity::Principal>,
) -> ApiResult<Vec<Conversation>> {
    Ok(Json(
        rt.store.list_conversations_for(&principal.memory_scope())?,
    ))
}

/// 消息列表：在原有字段之外多一个 `card`（AG.4 对话里的卡片；没有卡片时为 null）
async fn list_messages(
    State(rt): State<AppState>,
    Extension(principal): Extension<identity::Principal>,
    Path(id): Path<String>,
) -> ApiResult<Vec<an_core::MessageView>> {
    // #515 / REQ-05：非本人会话按不存在处理（不泄露存在性）
    match rt.store.conversation_owner(&id)? {
        Some(owner) if owner == principal.memory_scope() => {}
        _ => return Err(not_found("会话")),
    }
    Ok(Json(rt.store.list_message_views(&id, None)?))
}

/// 在会话里生成确认卡（AG.4：用户在选择卡上点选后调用）。只校验、不写配置；确认仍要凭证
async fn propose_in_conversation(
    State(rt): State<AppState>,
    Path(id): Path<String>,
    Json(change): Json<an_runtime::agent_config::ChangeRequest>,
) -> ApiResult<an_core::MessageView> {
    rt.store
        .get_conversation(&id)?
        .ok_or_else(|| not_found("会话"))?;
    rt.agents
        .propose_in_conversation(&id, change)
        .map(Json)
        .map_err(config_error)
}

#[derive(Deserialize)]
struct SendMessage {
    text: String,
}

/// #590 M1：send_message 的错误载体——Box 装箱大体积 Response（clippy result_large_err）。
struct RespErr(Box<axum::response::Response>);

impl IntoResponse for RespErr {
    fn into_response(self) -> axum::response::Response {
        *self.0
    }
}

async fn send_message(
    State(rt): State<AppState>,
    Extension(principal): Extension<identity::Principal>,
    Path(id): Path<String>,
    Json(body): Json<SendMessage>,
) -> Result<Json<an_runtime::conversation::TurnOutcome>, RespErr> {
    if body.text.trim().is_empty() {
        return Err(RespErr(Box::new(
            AppError(StatusCode::BAD_REQUEST, "消息不能为空".into()).into_response(),
        )));
    }
    rt.store
        .get_conversation(&id)
        .map_err(|e| RespErr(Box::new(AppError::from(e).into_response())))?
        .ok_or_else(|| RespErr(Box::new(not_found("会话").into_response())))?;
    // 回合放进独立任务执行：刷新页面会断开这次 HTTP 请求，如果回合直接跑在请求的 future 里，
    // 请求被丢弃时回合也会中途终止（LLM 调用被断开，助手消息不落库）。
    // 独立任务不受请求生命周期影响，回合会照常完成；请求还连着时仍同步返回结果。
    let text = body.text.trim().to_string();
    let user = principal.memory_scope();
    let turn_rt = rt.clone();
    let turn = tokio::spawn(async move {
        turn_rt
            .conversation
            .handle_message_as(&user, &id, &text)
            .await
    });
    let outcome = match turn.await {
        Ok(Ok(o)) => o,
        Ok(Err(e)) => {
            // #590 M1：@ 指名失败 → 400 + 明确错误 + 可指名候选（CH-P3 不静默回退）
            if let Some(me) = e.downcast_ref::<an_runtime::mention::MentionError>() {
                return Err(RespErr(Box::new(
                    (
                        StatusCode::BAD_REQUEST,
                        Json(json!({
                            "error": me.message(),
                            "candidates": me.candidates(),
                        })),
                    )
                        .into_response(),
                )));
            }
            return Err(RespErr(Box::new(
                AppError(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    format!("回合执行失败：{e:#}"),
                )
                .into_response(),
            )));
        }
        Err(join) => {
            return Err(RespErr(Box::new(
                AppError(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    format!("回合执行异常：{join}"),
                )
                .into_response(),
            )));
        }
    };
    Ok(Json(outcome))
}

#[derive(Deserialize)]
struct TaskQuery {
    conversation_id: Option<String>,
}

async fn list_tasks(
    State(rt): State<AppState>,
    Extension(principal): Extension<identity::Principal>,
    Query(q): Query<TaskQuery>,
) -> ApiResult<Vec<TaskRecord>> {
    // #397 P2/S2b：任务随会话派生归属，列表只返回调用者可见任务
    Ok(Json(rt.store.list_tasks_for(
        &principal.memory_scope(),
        q.conversation_id.as_deref(),
    )?))
}

#[derive(Serialize)]
struct TaskDetail {
    task: TaskRecord,
    events: Vec<TaskEvent>,
}

#[derive(Deserialize)]
struct AfterQuery {
    /// 只返回这条事件之后的新事件（任务详情增量刷新）
    after: Option<String>,
}

async fn get_task(
    State(rt): State<AppState>,
    Extension(principal): Extension<identity::Principal>,
    Path(id): Path<String>,
    Query(q): Query<AfterQuery>,
) -> ApiResult<TaskDetail> {
    let task = rt.store.get_task(&id)?.ok_or_else(|| not_found("任务"))?;
    // #397 P2/S2b：任务随会话派生归属；他人任务与不存在任务同形 404（不泄漏存在性）
    require_task_owner(rt.store.as_ref(), &principal, &id)?;
    // 状态行已经落库，对应的事件可能还在写队列里。先等队列写完，详情里的时间线才完整。
    rt.store.flush_events();
    Ok(Json(TaskDetail {
        events: rt.store.list_events_after(&id, q.after.as_deref())?,
        task,
    }))
}

async fn cancel_task(
    State(rt): State<AppState>,
    Extension(principal): Extension<identity::Principal>,
    Path(id): Path<String>,
) -> ApiResult<serde_json::Value> {
    rt.store.get_task(&id)?.ok_or_else(|| not_found("任务"))?;
    // #397 P2/S2b：他人任务与不存在任务同形 404（不泄漏存在性）
    require_task_owner(rt.store.as_ref(), &principal, &id)?;
    let cancelled = rt.orchestrator.cancel(&id)?;
    Ok(Json(json!({ "cancelled": cancelled })))
}

#[derive(Deserialize)]
struct FeedbackBody {
    message_id: String,
    original_action: String,
    #[serde(default)]
    original_role: Option<String>,
    correct_action: String,
    #[serde(default)]
    correct_role: Option<String>,
    #[serde(default)]
    note: String,
}

fn blank_to_none(value: Option<String>) -> Option<String> {
    value.and_then(|s| {
        let t = s.trim().to_string();
        if t.is_empty() {
            None
        } else {
            Some(t)
        }
    })
}

/// 记下一次派发纠错。成功和失败都用 `{status, data, message}`。
/// `message_id` 必须指向已存在的消息（审计 B-06，#823）：不存在返回 404 且不写库。
async fn post_feedback(State(rt): State<AppState>, Json(body): Json<FeedbackBody>) -> Response {
    match rt.store.message_exists(&body.message_id) {
        Ok(true) => {}
        Ok(false) => {
            return (
                StatusCode::NOT_FOUND,
                Json(json!({
                    "status": "error",
                    "data": null,
                    "message": "message_id 对应的消息不存在"
                })),
            )
                .into_response()
        }
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "status": "error", "data": null, "message": e.to_string() })),
            )
                .into_response()
        }
    }
    let saved = an_runtime::store::RoutingFeedback {
        id: an_core::new_id("fb"),
        message_id: body.message_id,
        original_action: body.original_action,
        original_role: blank_to_none(body.original_role),
        correct_action: body.correct_action,
        correct_role: blank_to_none(body.correct_role),
        note: body.note,
        created_at: an_core::now(),
    };
    match rt.store.insert_feedback(&saved) {
        Ok(()) => (
            StatusCode::OK,
            Json(json!({ "status": "success", "data": { "id": saved.id }, "message": "" })),
        )
            .into_response(),
        Err(e) => {
            let message = e.to_string();
            let code = if message.contains("不能为空")
                || message.contains("动作只能")
                || message.contains("未知角色")
            {
                StatusCode::BAD_REQUEST
            } else {
                StatusCode::INTERNAL_SERVER_ERROR
            };
            (
                code,
                Json(json!({ "status": "error", "data": null, "message": message })),
            )
                .into_response()
        }
    }
}

async fn approve_task(
    State(rt): State<AppState>,
    Extension(principal): Extension<identity::Principal>,
    Path(id): Path<String>,
) -> ApiResult<serde_json::Value> {
    rt.store.get_task(&id)?.ok_or_else(|| not_found("任务"))?;
    // #397 P2/S2b：归属闸（他人任务 404 同形）+ approve 范围闸（夹具默认全量，行为兼容）
    require_task_owner(rt.store.as_ref(), &principal, &id)?;
    if authz::authorize(
        &principal,
        identity::Scope::Approve,
        &authz::Resource::Task(id.clone()),
        rt.store.as_ref(),
    ) == authz::Decision::Deny
    {
        return Err(AppError(StatusCode::FORBIDDEN, "无 approve 授权".into()));
    }
    rt.orchestrator
        .approve(&id)
        .map_err(|e| AppError(StatusCode::CONFLICT, format!("{e:#}")))?;
    Ok(Json(json!({ "approved": true })))
}

#[derive(Deserialize)]
struct ReviewVerdictBody {
    /// `accept` | `reject`
    verdict: String,
    #[serde(default)]
    note: String,
}

/// 审查后人工验收（WP2）：仅 `NEEDS_HUMAN` 且有 result 可调用。
async fn review_verdict(
    State(rt): State<AppState>,
    Extension(principal): Extension<identity::Principal>,
    Path(id): Path<String>,
    Json(body): Json<ReviewVerdictBody>,
) -> ApiResult<serde_json::Value> {
    rt.store.get_task(&id)?.ok_or_else(|| not_found("任务"))?;
    // #397 P2/S2b：他人任务与不存在任务同形 404（不泄漏存在性）
    require_task_owner(rt.store.as_ref(), &principal, &id)?;
    let accept = match body.verdict.as_str() {
        "accept" => true,
        "reject" => false,
        other => {
            return Err(AppError(
                StatusCode::BAD_REQUEST,
                format!("verdict 只能是 accept 或 reject，收到 {other}"),
            ));
        }
    };
    rt.orchestrator
        .human_review_verdict(&id, accept, &body.note)
        .await
        .map_err(|e| AppError(StatusCode::CONFLICT, format!("{e:#}")))?;
    Ok(Json(json!({ "ok": true, "verdict": body.verdict })))
}

#[derive(Deserialize)]
struct LimitQuery {
    limit: Option<usize>,
}

async fn route_logs(
    State(rt): State<AppState>,
    Query(q): Query<LimitQuery>,
) -> ApiResult<Vec<an_core::RouteLog>> {
    Ok(Json(
        rt.store.list_route_logs(q.limit.unwrap_or(50).min(500))?,
    ))
}

#[derive(Deserialize)]
struct EventQuery {
    conversation_id: Option<String>,
}

/// SSE：推送任务事件；可按会话过滤
/// #397 P2/S2b：任务归属闸——他人任务与不存在任务同形 404（不泄漏存在性）。
/// 归属随会话派生；孤儿任务折算 local（store.task_owner 已处理）。
fn require_task_owner(
    store: &an_runtime::store::Store,
    principal: &identity::Principal,
    task_id: &str,
) -> Result<(), AppError> {
    let owner = store
        .task_owner(task_id)
        .map_err(|e| AppError(StatusCode::INTERNAL_SERVER_ERROR, format!("{e:#}")))?
        .unwrap_or_else(|| an_runtime::session_materials::LOCAL_USER.to_string());
    if owner != principal.memory_scope() {
        return Err(not_found("任务"));
    }
    Ok(())
}

async fn events(
    State(rt): State<AppState>,
    Extension(principal): Extension<identity::Principal>,
    Query(q): Query<EventQuery>,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    // #397 P2/S2b：事件流按会话归属过滤（订阅时快照归属映射；孤儿会话事件按 local）。
    // 快照后新建的会话不在映射内——桌面 UI 按会话订阅，属可接受限制。
    let scope = principal.memory_scope();
    // fail-closed：归属映射读取失败按空映射处理（任何事件都不放行），记 warn
    let owner_map: std::collections::HashMap<String, String> = match rt.store.conversation_owners()
    {
        Ok(rows) => rows.into_iter().collect(),
        Err(e) => {
            tracing::warn!(
                event = "identity.events_owner_map_failed",
                error = %e,
                "事件流归属映射读取失败，按空处理（fail-closed）"
            );
            std::collections::HashMap::new()
        }
    };
    let local = an_runtime::session_materials::LOCAL_USER.to_string();
    let stream = BroadcastStream::new(rt.bus.subscribe()).filter_map(move |item| {
        // 订阅者落后太多时 broadcast 会返回 Lagged 错误，这里直接跳过
        let ev = item.ok()?;
        let owner = owner_map
            .get(&ev.conversation_id)
            .cloned()
            .unwrap_or_else(|| local.clone());
        if owner != scope {
            return None;
        }
        if q.conversation_id
            .as_ref()
            .is_some_and(|c| *c != ev.conversation_id)
        {
            return None;
        }
        Some(Ok(Event::default()
            .event("task_event")
            .json_data(&ev)
            .unwrap_or_default()))
    });
    Sse::new(stream).keep_alive(KeepAlive::new().interval(Duration::from_secs(15)))
}

// ───────────────────────── 节点 ─────────────────────────

async fn list_nodes(State(rt): State<AppState>) -> Json<serde_json::Value> {
    Json(json!({ "discovered": rt.nodes.discovered(), "paired": rt.nodes.paired() }))
}

#[derive(Deserialize)]
struct PairBody {
    address: String,
    code: String,
}

async fn pair_node(
    State(rt): State<AppState>,
    Json(body): Json<PairBody>,
) -> ApiResult<an_runtime::nodes::PairedNode> {
    rt.nodes
        .pair(&body.address, &body.code)
        .await
        .map(Json)
        .map_err(|e| {
            let status = if e.code == an_core::codes::NODE_UNREACHABLE {
                StatusCode::BAD_GATEWAY
            } else {
                StatusCode::BAD_REQUEST
            };
            AppError(status, e.to_string())
        })
}

async fn unpair_node(
    State(rt): State<AppState>,
    Path(id): Path<String>,
) -> ApiResult<serde_json::Value> {
    let removed = rt.nodes.unpair(&id)?;
    if !removed {
        return Err(not_found("节点"));
    }
    Ok(Json(json!({ "unpaired": true })))
}

// ───────────────────────── 诊断 ─────────────────────────

/// 诊断接口：给人看，也给自动排查脚本看。
/// 包含最近的 WARN / ERROR（带错误码和关联 id）、按错误码统计、agent 与执行组、节点状态、LLM 连通性。
async fn diagnostics(State(rt): State<AppState>) -> Json<serde_json::Value> {
    let groups: serde_json::Map<String, serde_json::Value> = an_core::Role::ALL
        .iter()
        .map(|r| {
            let v = match rt.registry.group_ids(*r) {
                Ok(ids) => json!({ "members": ids, "enabled": rt.registry.is_enabled(*r) }),
                Err(e) => json!({ "error": e.to_string() }),
            };
            (r.as_str().to_string(), v)
        })
        .collect();
    let backends = rt.backends.status().await;
    let llm = match backends.iter().find(|b| b.roles.contains(&"conversation")) {
        Some(b) if b.ok => json!({ "ok": true, "models": b.server_models }),
        Some(b) => {
            json!({ "ok": false, "code": an_core::codes::LLM_UNREACHABLE, "error": b.error })
        }
        None => {
            json!({ "ok": false, "code": an_core::codes::LLM_UNREACHABLE, "error": "没有 conversation 后端" })
        }
    };
    Json(json!({
        "version": env!("CARGO_PKG_VERSION"),
        "time": an_core::now(),
        "llm": llm,
        "backends": backends,
        "groups": groups,
        "agents": rt.registry.cards(),
        "nodes": { "paired": rt.nodes.paired(), "discovered": rt.nodes.discovered() },
        "problem_counts": rt.diagnostics.counts_by_code(),
        "recent_problems": rt.diagnostics.recent(100),
    }))
}
