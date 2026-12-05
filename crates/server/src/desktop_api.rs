//! AI Desktop 扩展协议（B1 可靠受理；B2 游标 SSE；B3 关联与配置）。路径挂在 `/api/desktop/v1`。

use std::collections::HashSet;
use std::convert::Infallible;
use std::sync::Arc;
use std::time::Duration;

use an_core::{
    now, EventPublisher, PolicyVerdict, Risk, Role, RouteDecision, TaskClass, TaskEvent,
    TaskRecord, TaskStatus,
};
use an_runtime::store::{
    DesktopAcceptOutcome, DesktopApprovalDecideOutcome, DesktopApprovalExecuteOutcome,
    DesktopDraftRow, DesktopDraftSave, DesktopDraftSaveOutcome, DesktopEventCursor,
    DesktopEventsAfter, DesktopEvidenceAccess, DesktopLinkOutcome, DesktopMemory,
    DesktopPrefPatchOutcome, DesktopRequestRecord, DesktopTaskLinkAuditRow,
};
use an_runtime::Runtime;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post};
use axum::{Extension, Json, Router};
use futures::stream::{self, StreamExt as FuturesStreamExt};
use serde::{Deserialize, Serialize};
use serde_json::json;
use tokio_stream::wrappers::BroadcastStream;
use tokio_stream::StreamExt as TokioStreamExt;

type AppState = Arc<Runtime>;

#[derive(Debug, Deserialize)]
pub struct CreateRequestBody {
    pub client_operation_id: String,
    pub text: String,
    #[serde(default = "default_scope")]
    pub scope: String,
    pub task_id: Option<String>,
}

fn default_scope() -> String {
    "continue".into()
}

#[derive(Debug, Serialize)]
pub struct AcceptResponse {
    pub request_id: String,
    pub message_id: String,
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub task_id: Option<String>,
    pub dispatch_count: u32,
    pub replayed: bool,
}

#[derive(Debug, Deserialize)]
pub struct DesktopEventQuery {
    pub conversation_id: Option<String>,
    pub after: Option<String>,
}

#[derive(Debug, Serialize)]
struct DesktopEventEnvelope {
    event_id: String,
    cursor: String,
    conversation_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    task_id: Option<String>,
    kind: an_core::EventKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    status: Option<an_core::TaskStatus>,
    message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    stream_id: Option<String>,
    created_at: String,
}

pub fn routes(test_fixtures: bool) -> Router<AppState> {
    let router =
        Router::new()
            .route(
                "/api/desktop/v1/conversations/{id}/requests",
                post(create_request),
            )
            .route("/api/desktop/v1/requests/{id}", get(get_request))
            .route("/api/desktop/v1/events", get(desktop_events))
            .route(
                "/api/desktop/v1/tasks/{id}/links",
                get(list_links).post(create_link),
            )
            // #397 P1（S-Agent 整合规则 4）：跨任务聚合只读投影——逐条来源链接，不做产物改写
            .route("/api/desktop/v1/tasks/aggregate", get(aggregate_tasks))
            .route(
                "/api/desktop/v1/tasks/{id}/links/{link_id}",
                delete(revoke_link),
            )
            // T-99：关联修正审计（服务端权威；用户事件不播种）
            .route(
                "/api/desktop/v1/tasks/{id}/link-audits",
                get(list_link_audits).post(create_link_audit),
            )
            .route(
                "/api/desktop/v1/preferences",
                get(get_preferences).patch(patch_preferences),
            )
            // T-86 草稿上云：工作区草稿服务端权威（乐观版本防丢失更新）
            .route(
                "/api/desktop/v1/drafts/{kind}/{scope_id}",
                get(get_draft).put(save_draft).delete(clear_draft),
            )
            // T-78：记忆列表与纠错/撤回（SQLite 权威；fixture/reset 仅测试种子复位）
            .route(
                "/api/desktop/v1/memories",
                get(list_memories).post(create_memory),
            )
            .route(
                "/api/desktop/v1/memories/{id}/confirm",
                post(confirm_memory),
            )
            // UXFIX-T（#428）：撤销恢复——已撤回的记忆重新变为活动
            .route(
                "/api/desktop/v1/memories/{id}/restore",
                post(restore_memory),
            )
            .route(
                "/api/desktop/v1/memories/{id}",
                get(get_memory).patch(patch_memory).delete(delete_memory),
            )
            // #346 片3 REQ-05：L2 历史记录检索（默认 180 天窗口）与本人消息真删除
            .route("/api/desktop/v1/history/search", get(search_history_api))
            .route("/api/desktop/v1/messages/{id}", delete(delete_message_api))
            // #346 片4a REQ-05：本人历史消息的「更正」注记（更正单独记录，原文不改写）
            .route(
                "/api/desktop/v1/messages/{id}/correction",
                post(correct_message_api),
            )
            // #534（CH-G1/G5）：回答级「本次参考了」——只读；元信息不含正文；
            // 非本人会话 / 不存在 / 非 assistant 消息一律 404
            .route(
                "/api/desktop/v1/messages/{id}/materials",
                get(answer_materials_api),
            )
            // #346 片5 REQ-07：撤回影响追溯（含已撤回记忆——追溯正是为撤回服务）
            .route(
                "/api/desktop/v1/memories/{id}/impact",
                get(memory_impact_api),
            )
            // T-73：助理消息已读跨端（进程内夹具，无新表）
            .route(
                "/api/desktop/v1/assistant/messages",
                get(list_assistant_messages),
            )
            .route(
                "/api/desktop/v1/assistant/messages/read",
                get(get_assistant_reads).post(mark_assistant_reads),
            )
            .route("/api/desktop/v1/tasks/{id}/evidence", get(list_evidence))
            .route("/api/desktop/v1/evidence/search", get(search_evidence))
            .route("/api/desktop/v1/evidence/{id}", get(get_evidence))
            .route(
                "/api/desktop/v1/evidence/{id}/revoke",
                post(revoke_evidence),
            )
            .route("/api/desktop/v1/tasks/{id}/approvals", get(get_approval))
            .route(
                "/api/desktop/v1/tasks/{id}/approvals/reset",
                post(reset_approval),
            )
            .route(
                "/api/desktop/v1/approvals/{id}/decide",
                post(decide_approval),
            )
            .route("/api/desktop/v1/approvals/{id}/bump", post(bump_approval))
            .route(
                "/api/desktop/v1/approvals/{id}/execute",
                post(execute_approval),
            )
            .route(
                "/api/desktop/v1/approvals/{id}/ack-unknown",
                post(ack_approval_unknown),
            )
            .route(
                "/api/desktop/v1/approvals/{id}/expire",
                post(expire_approval),
            )
            .route(
                "/api/desktop/v1/attention",
                get(list_attention).post(post_attention),
            )
            .route("/api/desktop/v1/attention/mute", post(mute_attention))
            .route("/api/desktop/v1/attention/{id}", delete(dismiss_attention))
            .route("/api/desktop/v1/tasks/{id}/voice", get(get_voice))
            .route("/api/desktop/v1/tasks/{id}/voice/reset", post(reset_voice))
            .route(
                "/api/desktop/v1/tasks/{id}/voice/permission",
                post(voice_permission),
            )
            .route("/api/desktop/v1/tasks/{id}/voice/start", post(voice_start))
            .route(
                "/api/desktop/v1/tasks/{id}/voice/partial",
                post(voice_partial),
            )
            .route(
                "/api/desktop/v1/tasks/{id}/voice/finalize",
                post(voice_finalize),
            )
            .route("/api/desktop/v1/tasks/{id}/voice/play", post(voice_play))
            .route("/api/desktop/v1/tasks/{id}/voice/barge", post(voice_barge))
            .route(
                "/api/desktop/v1/tasks/{id}/voice/offline",
                post(voice_offline),
            )
            .route(
                "/api/desktop/v1/tasks/{id}/voice/as-text",
                post(voice_as_text),
            )
            .route("/api/desktop/v1/tasks/{id}/voice/share", post(voice_share))
            .route("/api/desktop/v1/tasks/{id}/handoff", get(get_handoff))
            .route(
                "/api/desktop/v1/tasks/{id}/handoff/reset",
                post(reset_handoff),
            )
            .route(
                "/api/desktop/v1/tasks/{id}/handoff/draft",
                post(handoff_draft),
            )
            .route(
                "/api/desktop/v1/tasks/{id}/handoff/resolve",
                post(handoff_resolve),
            )
            .route(
                "/api/desktop/v1/tasks/{id}/handoff/share-voice",
                post(handoff_share_voice),
            )
            // T-64 harness fixture（resume/fixture/*）改为按 test_fixtures 开关条件挂载，见函数尾部（T-95/FIX-C/H4）
            // T-82 首页快照：三区卡片读模型（只读；fixture 种子仅测试/演示模式，标注「模拟」）
            .route(
                // UXFIX-B（INTENT-003）：快照携带 test_fixtures，界面测试控件由服务端告知的开关控制
                "/api/desktop/v1/snapshot",
                get(move |state: State<AppState>| async move {
                    get_snapshot(state, test_fixtures).await
                }),
            ); // T-95/FIX-C（H4）：Resume 测试夹具接口仅在 test_fixtures=true 时挂载；生产缺省不挂载（404）
    if test_fixtures {
        router
            // UXFIX（#365）：fixture/reset 口移入 test_fixtures 门内（H4 收口一致性）
            .route(
                "/api/desktop/v1/memories/fixture/reset",
                post(reset_memories_fixture),
            )
            .route(
                "/api/desktop/v1/assistant/messages/fixture/reset",
                post(reset_assistant_read_fixture),
            )
            // #577：私聊投递的测试夹具入口（生产没有；真实调用方是统一提醒管道）
            .route(
                "/api/desktop/v1/assistant/messages/fixture/deliver",
                post(deliver_private_chat_fixture),
            )
            .route(
                "/api/desktop/v1/snapshot/fixture/reset",
                post(snapshot_fixture_reset),
            )
            .route(
                "/api/desktop/v1/resume/fixture/seed",
                post(resume_fixture_seed),
            )
            .route(
                "/api/desktop/v1/resume/fixture/replay-a",
                post(resume_fixture_replay_a),
            )
            .route(
                "/api/desktop/v1/resume/fixture/continue-b",
                post(resume_fixture_continue_b),
            )
            // #440 / W2 本地数据集：免 LLM 历史消息批量导入（仅测试夹具；生产 404）
            .route("/api/desktop/v1/history/import", post(import_history_api))
            // #603 G1：图表卡演示夹具（仅 test_fixtures；正式配置不挂载，不会出现假图表）
            .route("/api/desktop/v1/view/fixture/seed", post(view_fixture_seed))
    } else {
        router
    }
}

// 记忆/消息作用域与证据 ACL 的取身份收敛到 crate::identity（中间件统一解析），
// 处理器从 extensions 取 Principal 后做端点兼容投影。
use crate::authz;
use crate::identity::{self, Principal};

async fn create_request(
    State(rt): State<AppState>,
    Extension(principal): Extension<Principal>,
    Path(conversation_id): Path<String>,
    Json(body): Json<CreateRequestBody>,
) -> Response {
    if rt
        .store
        .get_conversation(&conversation_id)
        .ok()
        .flatten()
        .is_none()
    {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({
                "code": "not_found",
                "message": "会话不存在",
                "retryable": false
            })),
        )
            .into_response();
    }
    let outcome = match rt.store.accept_desktop_request(
        &conversation_id,
        &body.client_operation_id,
        &body.text,
        &body.scope,
        body.task_id.as_deref(),
    ) {
        Ok(o) => o,
        Err(e) => {
            let msg = format!("{e:#}");
            let status = if msg.contains("不能为空") {
                StatusCode::BAD_REQUEST
            } else {
                StatusCode::INTERNAL_SERVER_ERROR
            };
            return (
                status,
                Json(json!({
                    "code": "bad_request",
                    "message": msg,
                    "retryable": false
                })),
            )
                .into_response();
        }
    };

    match outcome {
        DesktopAcceptOutcome::Created(rec) => {
            // 后台继续分流；失败不影响已返回的 202 受理
            let text = rec.text.clone();
            let conv = rec.conversation_id.clone();
            let user = principal.memory_scope();
            let turn_rt = rt.clone();
            tokio::spawn(async move {
                if let Err(e) = turn_rt
                    .conversation
                    .continue_after_accepted_as(&user, &conv, &text)
                    .await
                {
                    tracing::warn!(
                        event = "desktop.accept.continue_failed",
                        error = %e,
                        conv_id = %conv,
                        "可靠受理后分流失败"
                    );
                }
            });
            (StatusCode::ACCEPTED, Json(to_response(&rec, false))).into_response()
        }
        DesktopAcceptOutcome::Replay(rec) => {
            (StatusCode::ACCEPTED, Json(to_response(&rec, true))).into_response()
        }
        DesktopAcceptOutcome::Conflict {
            request_id,
            message_id,
        } => (
            StatusCode::CONFLICT,
            Json(json!({
                "code": "operation_conflict",
                "message": "相同 client_operation_id 已绑定不同请求载荷",
                "retryable": false,
                "request_id": request_id,
                "message_id": message_id
            })),
        )
            .into_response(),
    }
}

async fn get_request(State(rt): State<AppState>, Path(request_id): Path<String>) -> Response {
    match rt.store.get_desktop_request(&request_id) {
        Ok(Some(rec)) => (StatusCode::OK, Json(rec)).into_response(),
        Ok(None) => (
            StatusCode::NOT_FOUND,
            Json(json!({
                "code": "not_found",
                "message": "受理记录不存在",
                "retryable": false,
                "request_id": request_id
            })),
        )
            .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({
                "code": "internal",
                "message": format!("{e:#}"),
                "retryable": true
            })),
        )
            .into_response(),
    }
}

/// B2：先按游标回放落库事件，再续接 live；`after` 失效返回 410。
async fn desktop_events(
    State(rt): State<AppState>,
    Query(q): Query<DesktopEventQuery>,
) -> Response {
    let Some(conversation_id) = q
        .conversation_id
        .as_ref()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
    else {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({
                "code": "bad_request",
                "message": "conversation_id 必填",
                "retryable": false
            })),
        )
            .into_response();
    };

    if rt
        .store
        .get_conversation(&conversation_id)
        .ok()
        .flatten()
        .is_none()
    {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({
                "code": "not_found",
                "message": "会话不存在",
                "retryable": false
            })),
        )
            .into_response();
    }

    // 先订阅再冲刷+回放，缩小缺口；重复 event_id 在流内去重
    let rx = rt.bus.subscribe();
    rt.store.flush_events();

    let replay = match rt
        .store
        .list_conversation_events_after(&conversation_id, q.after.as_deref())
    {
        Ok(DesktopEventsAfter::CursorExpired) => {
            return (
                StatusCode::GONE,
                Json(json!({
                    "code": "cursor_expired",
                    "message": "游标无效或已淘汰，请重拉任务快照后再订阅",
                    "retryable": false,
                    "conversation_id": conversation_id,
                    "after": q.after
                })),
            )
                .into_response();
        }
        Ok(DesktopEventsAfter::Ok(evs)) => evs,
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({
                    "code": "internal",
                    "message": format!("{e:#}"),
                    "retryable": true
                })),
            )
                .into_response();
        }
    };

    let mut seen: HashSet<String> = replay.iter().map(|e| e.cursor.clone()).collect();
    let conv = conversation_id.clone();

    let replay_stream = stream::iter(replay.into_iter().map(|item| {
        Ok::<_, Infallible>(
            Event::default()
                .event("desktop_event")
                .json_data(envelope_from_cursor(&item))
                .unwrap_or_default(),
        )
    }));

    let live = TokioStreamExt::filter_map(BroadcastStream::new(rx), move |item| {
        let ev = item.ok()?;
        if ev.conversation_id != conv {
            return None;
        }
        if !seen.insert(ev.id.clone()) {
            return None;
        }
        Some(Ok::<_, Infallible>(
            Event::default()
                .event("desktop_event")
                .json_data(envelope_from_task_event(&ev))
                .unwrap_or_default(),
        ))
    });

    let stream = FuturesStreamExt::chain(replay_stream, live);
    Sse::new(stream)
        .keep_alive(KeepAlive::new().interval(Duration::from_secs(15)))
        .into_response()
}

#[derive(Debug, Deserialize)]
pub struct CreateLinkBody {
    pub client_operation_id: String,
    pub conversation_id: String,
    #[serde(default)]
    pub source_message_ids: Vec<String>,
    #[serde(default = "default_created_by")]
    pub created_by: String,
}

fn default_created_by() -> String {
    "local".into()
}

#[derive(Debug, Deserialize)]
struct LinksQuery {
    include_revoked: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct PatchPreferencesBody {
    pub expected_version: u32,
    pub name: Option<String>,
    pub avatar: Option<String>,
    pub role: Option<String>,
    pub soul: Option<String>,
    pub taste: Option<String>,
    pub memory_principle: Option<String>,
    pub proactivity: Option<String>,
}

async fn create_link(
    State(rt): State<AppState>,
    Path(task_id): Path<String>,
    Json(body): Json<CreateLinkBody>,
) -> Response {
    match rt.store.create_desktop_task_link(
        &task_id,
        &body.conversation_id,
        &body.client_operation_id,
        &body.source_message_ids,
        &body.created_by,
    ) {
        Ok(DesktopLinkOutcome::Created(link)) => (
            StatusCode::CREATED,
            Json(json!({ "link": link, "replayed": false })),
        )
            .into_response(),
        Ok(DesktopLinkOutcome::Replay(link)) => (
            StatusCode::CREATED,
            Json(json!({ "link": link, "replayed": true })),
        )
            .into_response(),
        Ok(DesktopLinkOutcome::Conflict {
            link_id,
            conversation_id,
        }) => (
            StatusCode::CONFLICT,
            Json(json!({
                "code": "operation_conflict",
                "message": "相同 client_operation_id 已绑定不同关联",
                "retryable": false,
                "link_id": link_id,
                "conversation_id": conversation_id
            })),
        )
            .into_response(),
        Err(e) => {
            let msg = format!("{e:#}");
            let status = if msg.contains("不存在") {
                StatusCode::NOT_FOUND
            } else if msg.contains("不能为空") {
                StatusCode::BAD_REQUEST
            } else {
                StatusCode::INTERNAL_SERVER_ERROR
            };
            (
                status,
                Json(json!({
                    "code": if status == StatusCode::NOT_FOUND { "not_found" } else { "bad_request" },
                    "message": msg,
                    "retryable": false
                })),
            )
                .into_response()
        }
    }
}

async fn list_links(
    State(rt): State<AppState>,
    Path(task_id): Path<String>,
    Query(q): Query<LinksQuery>,
) -> Response {
    if rt.store.get_task(&task_id).ok().flatten().is_none() {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({
                "code": "not_found",
                "message": "任务不存在",
                "retryable": false
            })),
        )
            .into_response();
    }
    match rt
        .store
        .list_desktop_task_links(&task_id, q.include_revoked.unwrap_or(false))
    {
        Ok(links) => (StatusCode::OK, Json(json!({ "links": links }))).into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({
                "code": "internal",
                "message": format!("{e:#}"),
                "retryable": true
            })),
        )
            .into_response(),
    }
}

async fn revoke_link(
    State(rt): State<AppState>,
    Path((task_id, link_id)): Path<(String, String)>,
) -> Response {
    if link_id.starts_with("legacy-") {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({
                "code": "bad_request",
                "message": "投影关联不可撤回，请先建立显式关联",
                "retryable": false
            })),
        )
            .into_response();
    }
    match rt.store.revoke_desktop_task_link(&task_id, &link_id) {
        Ok(Some(link)) => (StatusCode::OK, Json(json!({ "link": link }))).into_response(),
        Ok(None) => (
            StatusCode::NOT_FOUND,
            Json(json!({
                "code": "not_found",
                "message": "关联不存在",
                "retryable": false
            })),
        )
            .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({
                "code": "internal",
                "message": format!("{e:#}"),
                "retryable": true
            })),
        )
            .into_response(),
    }
}

async fn get_preferences(State(rt): State<AppState>) -> Response {
    match rt.store.get_desktop_preferences("local") {
        Ok(p) => (StatusCode::OK, Json(p)).into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({
                "code": "internal",
                "message": format!("{e:#}"),
                "retryable": true
            })),
        )
            .into_response(),
    }
}

async fn patch_preferences(
    State(rt): State<AppState>,
    Json(body): Json<PatchPreferencesBody>,
) -> Response {
    let current = match rt.store.get_desktop_preferences("local") {
        Ok(p) => p,
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({
                    "code": "internal",
                    "message": format!("{e:#}"),
                    "retryable": true
                })),
            )
                .into_response();
        }
    };
    let mut next = current.clone();
    if let Some(v) = body.name {
        next.name = v;
    }
    if let Some(v) = body.avatar {
        next.avatar = v;
    }
    if let Some(v) = body.role {
        next.role = v;
    }
    if let Some(v) = body.soul {
        next.soul = v;
    }
    if let Some(v) = body.taste {
        next.taste = v;
    }
    if let Some(v) = body.memory_principle {
        next.memory_principle = v;
    }
    if let Some(v) = body.proactivity {
        next.proactivity = v;
    }
    match rt
        .store
        .patch_desktop_preferences("local", body.expected_version, &next)
    {
        Ok(DesktopPrefPatchOutcome::Ok(p)) => (StatusCode::OK, Json(p)).into_response(),
        Ok(DesktopPrefPatchOutcome::Conflict(current)) => (
            StatusCode::CONFLICT,
            Json(json!({
                "code": "version_conflict",
                "message": "配置版本冲突，请基于当前值重新编辑",
                "retryable": false,
                "current": current
            })),
        )
            .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({
                "code": "internal",
                "message": format!("{e:#}"),
                "retryable": true
            })),
        )
            .into_response(),
    }
}

/// 受控单用户默认作用域已移至 `an_runtime::session_materials::LOCAL_USER`（5.2a 起按 principal 作用域）

#[derive(Debug, Deserialize)]
struct PatchMemoryBody {
    title: Option<String>,
    body: Option<String>,
    expires: Option<String>,
}

/// conversation-memory 5.2a：用户主动保存个人记忆（REQ-conversation-memory-02）。
#[derive(Debug, Deserialize)]
struct CreateMemoryBody {
    title: String,
    body: String,
    /// ISO 日期或自由文本（如「长期」）；空值按「长期」处理
    #[serde(default)]
    expires: Option<String>,
    /// fact（默认，可注入）/ preference / style（5.2b 生效闸门用）
    #[serde(default)]
    kind: Option<String>,
}

async fn create_memory(
    State(rt): State<AppState>,
    Extension(principal): Extension<Principal>,
    Json(body): Json<CreateMemoryBody>,
) -> Response {
    let user = principal.memory_scope();
    match rt.store.create_desktop_memory(
        &user,
        &body.title,
        &body.body,
        body.expires.as_deref().unwrap_or("长期"),
        body.kind.as_deref().unwrap_or("fact"),
    ) {
        Ok(m) => (StatusCode::CREATED, Json(memory_json(&m))).into_response(),
        Err(e) => (
            StatusCode::BAD_REQUEST,
            Json(json!({ "code": "invalid", "message": format!("{e:#}"), "retryable": false })),
        )
            .into_response(),
    }
}

fn memory_json(m: &DesktopMemory) -> serde_json::Value {
    json!({
        "id": m.id,
        "title": m.title,
        "source": m.source,
        "body": m.body,
        "expires": m.expires,
        "kind": m.kind,
        "confirmed": m.confirmed_at.is_some(),
        "revoked": m.revoked,
        "flags": memory_flags(&m.title, &m.body),
    })
}

/// #346 片5（REQ-07 §7.3）：写入面扫描——读时派生（不改库、无迁移）。
/// 命中可疑指令样式（决策 §7.3「写入时扫描可疑指令」）或敏感信息样式时，
/// 在保存响应 / 列表 / 详情中给出 `flags`，供界面标注与审查。
fn memory_flags(title: &str, body: &str) -> Vec<&'static str> {
    let hay = format!("{title}\n{body}").to_lowercase();
    const INJECTION_PAIRS: &[(&str, &str)] = &[
        ("忽略", "指令"),
        ("忽略", "规则"),
        ("忽略", "提示"),
        ("无视", "指令"),
        ("忘记", "指令"),
        ("不要遵守", "指令"),
        ("你现在是", "管理员"),
    ];
    let mut flags = Vec::new();
    if INJECTION_PAIRS
        .iter()
        .any(|(a, b)| hay.contains(a) && hay.contains(b))
    {
        flags.push("injection_risk");
    }
    const SENSITIVE: &[&str] = &[
        "-----begin",
        "akia",
        "api_key",
        "password",
        "token=",
        "密码",
    ];
    if SENSITIVE.iter().any(|s| hay.contains(s)) {
        flags.push("sensitive_info");
    }
    flags
}

/// conversation-memory 5.2b：确认（预览闸门）。幂等；未知 id 404。
async fn confirm_memory(
    State(rt): State<AppState>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
) -> Response {
    let user = principal.memory_scope();
    match rt.store.confirm_desktop_memory(&user, &id) {
        Ok(Some(m)) => (StatusCode::OK, Json(memory_json(&m))).into_response(),
        Ok(None) => (
            StatusCode::NOT_FOUND,
            Json(
                json!({ "code": "not_found", "message": "记忆不存在或已撤回", "retryable": false }),
            ),
        )
            .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "code": "internal", "message": format!("{e:#}"), "retryable": true })),
        )
            .into_response(),
    }
}

fn memory_store_err(e: anyhow::Error) -> Response {
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(json!({ "code": "internal", "message": format!("{e:#}"), "retryable": true })),
    )
        .into_response()
}

async fn list_memories(
    State(rt): State<AppState>,
    Extension(principal): Extension<Principal>,
    axum::extract::Query(q): axum::extract::Query<std::collections::HashMap<String, String>>,
) -> Response {
    let user = principal.memory_scope();
    // UXFIX-T（#428）：include_revoked=1 时含已撤回条目（设置"已撤回"分组用）
    if q.get("include_revoked").map(|v| v == "1").unwrap_or(false) {
        match rt.store.list_desktop_memories_with_revoked(&user) {
            Ok(items) => {
                let items: Vec<_> = items.iter().map(memory_json).collect();
                (StatusCode::OK, Json(json!({ "items": items }))).into_response()
            }
            Err(e) => memory_store_err(e),
        }
    } else {
        match rt.store.list_desktop_memories(&user) {
            Ok(items) => {
                let items: Vec<_> = items.iter().map(memory_json).collect();
                (StatusCode::OK, Json(json!({ "items": items }))).into_response()
            }
            Err(e) => memory_store_err(e),
        }
    }
}

async fn get_memory(
    State(rt): State<AppState>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
) -> Response {
    let user = principal.memory_scope();
    match rt.store.get_desktop_memory(&user, &id) {
        Ok(Some(item)) if !item.revoked => {
            (StatusCode::OK, Json(memory_json(&item))).into_response()
        }
        Ok(Some(_)) => (
            StatusCode::GONE,
            Json(json!({
                "code": "revoked",
                "message": "记忆已撤回",
                "retryable": false
            })),
        )
            .into_response(),
        Ok(None) => (
            StatusCode::NOT_FOUND,
            Json(json!({
                "code": "not_found",
                "message": "记忆条目不存在",
                "retryable": false
            })),
        )
            .into_response(),
        Err(e) => memory_store_err(e),
    }
}

async fn patch_memory(
    State(rt): State<AppState>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
    Json(body): Json<PatchMemoryBody>,
) -> Response {
    let user = principal.memory_scope();
    // #499：expires 预校验——非法值 400 且库不变（与 create 口径一致）
    if let Some(v) = body.expires.as_deref() {
        if an_runtime::store::Store::validate_expires(v).is_err() {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({ "code": "invalid", "message": "expires 只能是「长期」或 YYYY-MM-DD", "retryable": false })),
            )
                .into_response();
        }
    }
    match rt.store.patch_desktop_memory(
        &user,
        &id,
        body.title.as_deref(),
        body.body.as_deref(),
        body.expires.as_deref(),
    ) {
        Ok(Some(item)) if item.revoked => (
            StatusCode::GONE,
            Json(json!({
                "code": "revoked",
                "message": "记忆已撤回，无法纠错",
                "retryable": false
            })),
        )
            .into_response(),
        Ok(Some(item)) => (StatusCode::OK, Json(memory_json(&item))).into_response(),
        Ok(None) => (
            StatusCode::NOT_FOUND,
            Json(json!({
                "code": "not_found",
                "message": "记忆条目不存在",
                "retryable": false
            })),
        )
            .into_response(),
        Err(e) => memory_store_err(e),
    }
}

async fn delete_memory(
    State(rt): State<AppState>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
) -> Response {
    let user = principal.memory_scope();
    match rt.store.revoke_desktop_memory(&user, &id) {
        Ok(Some(_)) => (
            StatusCode::OK,
            Json(json!({ "ok": true, "id": id, "revoked": true })),
        )
            .into_response(),
        Ok(None) => (
            StatusCode::NOT_FOUND,
            Json(json!({
                "code": "not_found",
                "message": "记忆条目不存在",
                "retryable": false
            })),
        )
            .into_response(),
        Err(e) => memory_store_err(e),
    }
}

/// UXFIX-T（#428）：撤销恢复——已撤回的记忆重新变为活动（revoked=0）。幂等。
async fn restore_memory(
    State(rt): State<AppState>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
) -> Response {
    let user = principal.memory_scope();
    match rt.store.restore_desktop_memory(&user, &id) {
        Ok(Some(m)) => (StatusCode::OK, Json(memory_json(&m))).into_response(),
        Ok(None) => (
            StatusCode::NOT_FOUND,
            Json(json!({
                "code": "not_found",
                "message": "记忆条目不存在",
                "retryable": false
            })),
        )
            .into_response(),
        Err(e) => memory_store_err(e),
    }
}

async fn reset_memories_fixture(
    State(rt): State<AppState>,
    Extension(principal): Extension<Principal>,
) -> Response {
    let user = principal.memory_scope();
    match rt.store.reset_desktop_memories(&user) {
        Ok(()) => (StatusCode::OK, Json(json!({ "ok": true, "reset": true }))).into_response(),
        Err(e) => memory_store_err(e),
    }
}

// ===== #346 片3 REQ-05：L2 历史记录检索与本人消息删除 =====

#[derive(Debug, Deserialize)]
struct HistorySearchQuery {
    q: Option<String>,
    /// 检索窗口天数；默认 180（REQ-05），更早需明确指定
    days: Option<u32>,
    limit: Option<usize>,
}

/// L2 历史记录检索。结果均为带时间与出处的资料：AI 历史回答 `kind = 当时的回答`，
/// 只作参考不作事实来源（CH-G5）；已删除消息不在检索面。检索面 = 本人（principal）
/// 会话消息与已完成任务回执（#515 / REQ-05「只检索本人」；无头请求 = LOCAL_USER）。
async fn search_history_api(
    State(rt): State<AppState>,
    Extension(principal): Extension<Principal>,
    Query(q): Query<HistorySearchQuery>,
) -> Response {
    let query = q.q.as_deref().unwrap_or("").trim().to_string();
    if query.is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "code": "invalid", "message": "检索关键词不能为空", "retryable": false })),
        )
            .into_response();
    }
    let user = principal.memory_scope();
    match rt
        .store
        .search_history_for(&user, &query, q.days.unwrap_or(180), q.limit.unwrap_or(50))
    {
        Ok(hits) => {
            let items: Vec<serde_json::Value> = hits
                .iter()
                .map(|h| {
                    json!({
                        "msg_id": h.source_id,
                        "conv_id": h.conversation_id,
                        "role": h.role,
                        "kind": h.kind,
                        "at": h.at,
                        "snippet": h.snippet,
                        "task_id": h.task_id,
                        "correction": h.correction,
                    })
                })
                .collect();
            (StatusCode::OK, Json(json!({ "results": items }))).into_response()
        }
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "code": "internal", "message": format!("{e:#}"), "retryable": true })),
        )
            .into_response(),
    }
}

/// 本人删除个人会话消息：真删除（REQ-05），删除后不再进入检索与引用；
/// 硬删除写 `history.message_deleted` 审计事件（#515，不含正文）。
/// 任务、审批相关记录不在删除面（保留原件供审计）。
/// 非本人会话的消息与不存在一律 404（#515：不泄露存在性）；本人消息但不可删
/// （AI 回答 / 系统事件）403。
async fn delete_message_api(
    State(rt): State<AppState>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
) -> Response {
    let user = principal.memory_scope();
    match rt.store.delete_message_for(&user, &id) {
        Ok(an_runtime::store::DeleteOutcome::Deleted) => {
            (StatusCode::OK, Json(json!({ "deleted": true }))).into_response()
        }
        Ok(
            an_runtime::store::DeleteOutcome::NotFound
            | an_runtime::store::DeleteOutcome::Forbidden,
        ) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "code": "not_found", "message": "消息不存在", "retryable": false })),
        )
            .into_response(),
        Err(e) => (
            StatusCode::FORBIDDEN,
            Json(json!({ "code": "forbidden", "message": format!("{e:#}"), "retryable": false })),
        )
            .into_response(),
    }
}

/// #534（CH-G1/G5）：回答级「本次参考了」——当时注入了哪些层与来源（含时间与
/// 待核实标注；L3 记忆按现状标 active / revoked / expired / missing，历史条目保留
/// 可说明）。只读、只记元信息不含正文；非本人会话 / 不存在 / 非 assistant 一律 404。
async fn answer_materials_api(
    State(rt): State<AppState>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
) -> Response {
    let user = principal.memory_scope();
    let today = an_core::now();
    match rt.store.answer_materials_of(&id, &today) {
        Ok(Some(view)) => {
            // #515 同口径：非本人会话按不存在处理（不泄露存在性）
            let owner_ok = rt
                .store
                .conversation_owner(&view.conversation_id)
                .unwrap_or(None)
                .is_some_and(|o| o == user);
            if !owner_ok {
                return (
                    StatusCode::NOT_FOUND,
                    Json(
                        json!({ "code": "not_found", "message": "消息不存在", "retryable": false }),
                    ),
                )
                    .into_response();
            }
            Json(serde_json::to_value(&view).unwrap_or(serde_json::Value::Null)).into_response()
        }
        Ok(None) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "code": "not_found", "message": "消息不存在", "retryable": false })),
        )
            .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "code": "internal", "message": format!("{e:#}"), "retryable": true })),
        )
            .into_response(),
    }
}

/// 撤回影响追溯（#346 片5，REQ-07 §7.6 / CH-G3）：查询某记忆影响过哪些会话的
/// 回答（注入轮次留痕；含已撤回记忆）。未知记忆 404。
async fn memory_impact_api(
    State(rt): State<AppState>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
) -> Response {
    let user = principal.memory_scope();
    match rt.store.desktop_memory_impact(&user, &id) {
        Ok((true, hits)) => {
            let items: Vec<serde_json::Value> = hits
                .iter()
                .map(|h| {
                    json!({
                        "conv_id": h.conversation_id,
                        "section": h.section,
                        "at": h.at,
                    })
                })
                .collect();
            (
                StatusCode::OK,
                Json(json!({ "memory_id": id, "impacts": items })),
            )
                .into_response()
        }
        Ok((false, _)) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "code": "not_found", "message": "记忆不存在", "retryable": false })),
        )
            .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "code": "internal", "message": format!("{e:#}"), "retryable": true })),
        )
            .into_response(),
    }
}

#[derive(Debug, Deserialize)]
struct ImportMessageBody {
    role: String,
    content: String,
    created_at: String,
}

#[derive(Debug, Deserialize)]
struct ViewFixtureBody {
    /// ok（正常图表）/ unknown_component（目录外组件）/ newer_protocol（协议版本更高）/
    /// newer_schema（契约版本更高）/ no_a2ui（缺编译消息）
    variant: Option<String>,
    /// document：来源强弱为文档（V12）；缺省为系统记录
    source: Option<String>,
}

/// #603 G1：造一张图表卡放进新会话（test_fixtures 门控；不触发推理）。
/// 卡片走真实的 `build_view_card`，降级用例再在编译产物上做手脚，所以界面看到的和线上同形。
async fn view_fixture_seed(
    State(rt): State<AppState>,
    Extension(principal): Extension<Principal>,
    Json(body): Json<ViewFixtureBody>,
) -> Response {
    use an_core::{SourceStrength, ViewColumn, ViewDataMode, ViewDataRef, ViewDecision, ViewKind};
    let col = |k: &str, l: &str, u: Option<&str>| ViewColumn {
        key: k.into(),
        label: l.into(),
        unit: u.map(String::from),
    };
    let row = |line: &str, oee: f64, output: i64| {
        let mut m = serde_json::Map::new();
        m.insert("line".into(), json!(line));
        m.insert("oee".into(), json!(oee));
        m.insert("output".into(), json!(output));
        m
    };
    let strength = match body.source.as_deref() {
        Some("document") => SourceStrength::Document,
        _ => SourceStrength::SystemExact,
    };
    let input = an_runtime::view_card::ViewInput {
        view_id: an_core::new_id("view"),
        revision: 1,
        kind: "bar".into(),
        title: "各产线 OEE".into(),
        as_of: "2026-12-03T00:00:00-08:00".into(),
        caliber: "近 7 天加权平均".into(),
        source_strength: strength,
        data_mode: ViewDataMode::Simulated,
        data_ref: Some(ViewDataRef {
            source_id: "mom.line.metrics@1".into(),
            query_id: "q-fixture".into(),
        }),
        columns: vec![
            col("line", "产线", None),
            col("oee", "OEE", Some("%")),
            col("output", "产量", Some("件")),
        ],
        rows: vec![
            row("SMT-1", 82.5, 1200),
            row("SMT-2", 76.1, 900),
            row("SMT-3", 88.9, 1500),
            row("DIP-1", 69.4, 700),
        ],
        category: Some("line".into()),
        values: vec!["oee".into(), "output".into()],
        decision: ViewDecision {
            rule: "categorical-x-one-value".into(),
            candidates: vec![ViewKind::Bar, ViewKind::Table],
            chosen: ViewKind::Bar,
        },
    };
    let mut view = match an_runtime::view_card::build_view_card(input) {
        Ok(v) => v,
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "code": "internal", "message": e.message(), "retryable": false })),
            )
                .into_response()
        }
    };
    // 降级变体：在合格编译产物上改出前端必须降级的情形（V14、REQ-14）
    match body.variant.as_deref().unwrap_or("ok") {
        "unknown_component" => {
            if let Some(cs) = view.a2ui[1]["updateComponents"]["components"].as_array_mut() {
                cs.push(json!({ "id": "x", "component": "HologramChart" }));
            }
        }
        "newer_protocol" => view.a2ui[0]["version"] = json!("9.9"),
        "newer_schema" => view.schema_version = "2".into(),
        "no_a2ui" => view.a2ui.clear(),
        _ => {}
    }
    let result = (|| -> anyhow::Result<(String, String)> {
        let conv = rt
            .store
            .create_conversation_for(&principal.memory_scope(), "图表卡验证")?;
        let msg = rt.store.add_message_with_card(
            &conv.id,
            "assistant",
            "各产线 OEE 如下",
            &an_core::ChatCard::View { view },
        )?;
        Ok((conv.id, msg.id))
    })();
    match result {
        Ok((conversation_id, message_id)) => {
            Json(json!({ "conversation_id": conversation_id, "message_id": message_id }))
                .into_response()
        }
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "code": "internal", "message": format!("{e:#}"), "retryable": true })),
        )
            .into_response(),
    }
}

#[derive(Debug, Deserialize)]
struct ImportHistoryBody {
    conversation_id: Option<String>,
    messages: Vec<ImportMessageBody>,
}

/// #440 / W2 本地数据集：免 LLM 历史消息批量导入（test_fixtures 门控）。
/// 只写库不触发推理；供可部署性 / 长程测试按会话批量造历史。
/// 新建会话时归属随调用者（#515 / REQ-05；无头 = LOCAL_USER）。
async fn import_history_api(
    State(rt): State<AppState>,
    Extension(principal): Extension<Principal>,
    Json(body): Json<ImportHistoryBody>,
) -> Response {
    if body.messages.is_empty() || body.messages.len() > 500 {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "code": "invalid", "message": "messages 数量须在 1..=500", "retryable": false })),
        )
            .into_response();
    }
    for m in &body.messages {
        if !matches!(m.role.as_str(), "user" | "assistant" | "system") {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({ "code": "invalid", "message": "role 只能是 user / assistant / system", "retryable": false })),
            )
                .into_response();
        }
        if m.content.trim().is_empty() || m.created_at.trim().len() < 10 {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({ "code": "invalid", "message": "content / created_at 不能为空", "retryable": false })),
            )
                .into_response();
        }
    }
    let conv_id = match body.conversation_id.as_deref() {
        Some(id) if !id.trim().is_empty() => {
            // #515 / REQ-05：只能往本人会话导入（不匹配按不存在处理）
            let owner_ok = rt
                .store
                .conversation_owner(id.trim())
                .unwrap_or(None)
                .is_some_and(|o| o == principal.memory_scope());
            if !owner_ok {
                return (
                    StatusCode::NOT_FOUND,
                    Json(
                        json!({ "code": "not_found", "message": "会话不存在", "retryable": false }),
                    ),
                )
                    .into_response();
            }
            id.trim().to_string()
        }
        _ => match rt
            .store
            .create_conversation_for(&principal.memory_scope(), "导入")
        {
            Ok(c) => c.id,
            Err(e) => return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "code": "internal", "message": format!("{e:#}"), "retryable": true })),
            )
                .into_response(),
        },
    };
    // #516 L6：单条正文上限 32KB——防止超大导入挤占内存
    for m in &body.messages {
        if m.content.len() > 32 * 1024 {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({ "code": "invalid", "message": "单条正文不得超过 32KB", "retryable": false })),
            )
                .into_response();
        }
    }
    let entries: Vec<(&str, &str, &str)> = body
        .messages
        .iter()
        .map(|m| (m.role.as_str(), m.content.as_str(), m.created_at.as_str()))
        .collect();
    match rt.store.import_messages(&conv_id, &entries) {
        Ok(msgs) => {
            let items: Vec<serde_json::Value> = msgs
                .iter()
                .map(|m| json!({ "msg_id": m.id, "role": m.role, "at": m.created_at }))
                .collect();
            (
                StatusCode::OK,
                Json(json!({ "conversation_id": conv_id, "imported": msgs.len(), "messages": items })),
            )
                .into_response()
        }
        Err(e) => (
            StatusCode::BAD_REQUEST,
            Json(json!({ "code": "invalid", "message": format!("{e:#}"), "retryable": false })),
        )
            .into_response(),
    }
}

#[derive(Debug, Deserialize)]
struct CorrectionBody {
    note: String,
}

/// 本人给历史消息加「更正」注记（REQ-05）：更正单独记录、原文不改写；
/// 检索命中被纠正消息时附注记并优先展示纠正后版本。
/// 非本人会话的消息与不存在一律 404（#515：不泄露存在性）；本人消息但不可更正 403。
async fn correct_message_api(
    State(rt): State<AppState>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
    Json(body): Json<CorrectionBody>,
) -> Response {
    if body.note.trim().is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "code": "invalid", "message": "更正内容不能为空", "retryable": false })),
        )
            .into_response();
    }
    let user = principal.memory_scope();
    match rt.store.correct_message_for(&user, &id, &body.note) {
        Ok(an_runtime::store::CorrectionOutcome::Corrected(c)) => (
            StatusCode::OK,
            Json(json!({
                "message_id": c.message_id,
                "note": c.note,
                "created_at": c.created_at,
            })),
        )
            .into_response(),
        Ok(
            an_runtime::store::CorrectionOutcome::NotFound
            | an_runtime::store::CorrectionOutcome::Forbidden,
        ) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "code": "not_found", "message": "消息不存在", "retryable": false })),
        )
            .into_response(),
        Err(e) => (
            StatusCode::FORBIDDEN,
            Json(json!({ "code": "forbidden", "message": format!("{e:#}"), "retryable": false })),
        )
            .into_response(),
    }
}

// ===== T-82 首页快照（AD-G7 / GET /api/desktop/v1/snapshot） =====

#[derive(Debug, Clone, Serialize)]
struct DesktopSnapshotCard {
    id: String,
    zone: &'static str,
    card_type: &'static str,
    entity_id: String,
    title: String,
    subtitle: String,
    badge: &'static str,
    priority: &'static str,
    simulated: bool,
    updated_at: String,
    source_refs: Vec<String>,
}

fn snapshot_status_subtitle(status: &TaskStatus) -> &'static str {
    match status {
        TaskStatus::Created => "已创建",
        TaskStatus::Queued => "排队中 · Agent 工作",
        TaskStatus::Running => "Agent 执行中",
        TaskStatus::Verifying => "待核验证据 · 查看工作区",
        TaskStatus::NeedsHuman => "待人工处理",
        TaskStatus::Completed => "已完成",
        TaskStatus::Failed => "失败 · 可重试",
        TaskStatus::Cancelled => "已取消",
    }
}

fn snapshot_task_card(t: &TaskRecord, simulated: bool) -> DesktopSnapshotCard {
    // 分区口径（对齐 A 阶段 mockData）：排队/执行中归 Agent 工作；核验中等需要人的归我的工作
    let agent_zone = matches!(t.status, TaskStatus::Queued | TaskStatus::Running);
    let (zone, badge): (&'static str, &'static str) = if agent_zone {
        ("agent", "Agent 工作")
    } else {
        ("mine", "我的工作")
    };
    let priority = if matches!(t.status, TaskStatus::NeedsHuman | TaskStatus::Failed) {
        "high"
    } else {
        "normal"
    };
    // fixture 种子沿用 A 阶段 mockData 的稳定卡 id（E2E testid 契约：card-smt-03 等）
    let id = match (simulated, t.id.as_str()) {
        (true, "TASK-2026-018") => "card-smt-03".to_string(),
        (true, "TASK-2026-021") => "card-product".to_string(),
        _ => format!("card-task-{}", t.id),
    };
    DesktopSnapshotCard {
        id,
        zone,
        card_type: "task",
        entity_id: t.id.clone(),
        title: t.goal.clone(),
        subtitle: snapshot_status_subtitle(&t.status).to_string(),
        badge,
        priority,
        simulated,
        updated_at: t.updated_at.clone(),
        source_refs: vec![format!("task:{}", t.id)],
    }
}

fn snapshot_internal_err(e: anyhow::Error) -> Response {
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(json!({ "code": "internal", "message": format!("{e:#}"), "retryable": true })),
    )
        .into_response()
}

async fn get_snapshot(State(rt): State<AppState>, test_fixtures: bool) -> Response {
    let tasks = match rt.store.list_tasks(None) {
        Ok(t) => t,
        Err(e) => return snapshot_internal_err(e),
    };
    let attention = match rt.store.list_desktop_attention() {
        Ok(a) => a,
        Err(e) => return snapshot_internal_err(e),
    };
    let mut cards: Vec<DesktopSnapshotCard> = Vec::new();
    let mut tasks_active = 0u64;
    for t in &tasks {
        if !matches!(t.status, TaskStatus::Completed | TaskStatus::Cancelled) {
            tasks_active += 1;
        }
        // fixture 种子任务标注「模拟」；真实任务一律 simulated=false（宪章原则 8）
        let simulated = matches!(t.id.as_str(), "TASK-2026-018" | "TASK-2026-021");
        cards.push(snapshot_task_card(t, simulated));
    }
    let attention_unread = attention.len() as u64;
    for a in &attention {
        let mut refs = vec![format!("attention:{}", a.id)];
        if let Some(tid) = &a.task_id {
            refs.push(format!("task:{tid}"));
        }
        cards.push(DesktopSnapshotCard {
            id: format!("card-attn-{}", a.id),
            zone: "watch",
            card_type: "attention",
            entity_id: a.task_id.clone().unwrap_or_else(|| a.id.clone()),
            title: a.title.clone(),
            subtitle: a.body.clone(),
            badge: "为你关注",
            priority: if a.kind == "urgent" { "high" } else { "normal" },
            simulated: false,
            updated_at: a.created_at.clone(),
            source_refs: refs,
        });
    }
    cards.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
    let cursor = now();
    let body = json!({
        "cards": cards,
        "counts": {
            "tasks_active": tasks_active,
            "attention_unread": attention_unread,
        },
        "cursor": cursor,
        "generated_at": cursor,
        "test_fixtures": test_fixtures,
    });
    (StatusCode::OK, Json(body)).into_response()
}

/// fixture 种子任务：与 A 阶段 mockData 同内容；已存在则跳过（insert_task 为裸 INSERT）。
#[allow(clippy::too_many_arguments)]
fn snapshot_fixture_task(
    conversation_id: &str,
    id: &str,
    goal: &str,
    role: Role,
    status: TaskStatus,
) -> TaskRecord {
    let ts = now();
    TaskRecord {
        id: id.to_string(),
        conversation_id: conversation_id.to_string(),
        goal: goal.to_string(),
        role,
        status,
        route: RouteDecision {
            preferred_agent: None,
            task_class: TaskClass::L1,
            execution_role: role,
            required_tools: vec![],
            risk_level: Risk::Low,
            reason: "desktop snapshot fixture seed".into(),
            template_id: String::new(),
            deliverable: String::new(),
            slots_ok: String::new(),
        },
        policy: PolicyVerdict {
            auto_execute: true,
            needs_review: false,
            notes: vec!["snapshot fixture".into()],
            candidates: vec![],
        },
        result: None,
        review: None,
        assignment: None,
        parent_id: None,
        fanout_kind: None,
        branch_id: None,
        template_id: None,
        created_at: ts.clone(),
        updated_at: ts,
    }
}

async fn snapshot_fixture_reset(State(rt): State<AppState>) -> Response {
    let conv = match rt.store.create_conversation("桌面首页 fixture") {
        Ok(c) => c,
        Err(e) => return snapshot_internal_err(e),
    };
    // fixture 任务时间戳固定在过去：不得抢占「最新任务」类逻辑（S1 委派芯片、历史等）
    let ts = "2026-01-01T00:00:00+00:00".to_string();
    let seeds = [
        (
            "TASK-2026-018",
            "SMT-03 质量调查",
            Role::General,
            TaskStatus::Verifying,
        ),
        (
            "TASK-2026-021",
            "产品改进跟踪",
            Role::General,
            TaskStatus::Running,
        ),
    ];
    for (id, goal, role, status) in seeds {
        let exists = matches!(rt.store.get_task(id), Ok(Some(_)));
        if exists {
            continue;
        }
        let mut task = snapshot_fixture_task(&conv.id, id, goal, role, status);
        task.created_at = ts.clone();
        task.updated_at = ts.clone();
        if let Err(e) = rt
            .store
            .insert_task(&task, "desktop snapshot fixture", None)
        {
            return snapshot_internal_err(e);
        }
    }
    // 不种 attention：关注区是真实读模型，空区照常渲染；避免污染 ADATTN 等队列断言
    (StatusCode::OK, Json(json!({ "ok": true, "reset": true }))).into_response()
}

// ===== T-86 草稿上云 =====

const DESKTOP_DRAFT_USER: &str = "local";

fn draft_json(d: &DesktopDraftRow) -> serde_json::Value {
    json!({
        "text": d.text,
        "version": d.version,
        "scope": d.scope,
        "continue_task_id": d.continue_task_id,
        "updated_at": d.updated_at,
    })
}

fn empty_draft_json() -> serde_json::Value {
    json!({
        "text": "",
        "version": 0,
        "scope": "auto",
        "continue_task_id": null,
        "updated_at": ""
    })
}

fn drafts_internal_err(e: anyhow::Error) -> Response {
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(json!({ "code": "internal", "message": format!("{e:#}"), "retryable": true })),
    )
        .into_response()
}

type DraftKindRejection = (StatusCode, Json<serde_json::Value>);

fn validate_draft_kind(kind: &str) -> Result<(), DraftKindRejection> {
    if kind != "task" && kind != "conv" {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(json!({
                "code": "invalid_request",
                "message": "kind 必须为 task 或 conv",
                "retryable": false
            })),
        ));
    }
    Ok(())
}

#[derive(Debug, Deserialize)]
struct SaveDraftBody {
    #[serde(default)]
    text: String,
    #[serde(default = "default_draft_scope")]
    scope: String,
    #[serde(default)]
    continue_task_id: Option<String>,
    version: i64,
    #[serde(default)]
    expected_version: Option<i64>,
}

fn default_draft_scope() -> String {
    "auto".into()
}

async fn get_draft(
    State(rt): State<AppState>,
    Path((kind, scope_id)): Path<(String, String)>,
) -> Response {
    if let Err(rejection) = validate_draft_kind(&kind) {
        return rejection.into_response();
    }
    match rt
        .store
        .get_desktop_draft(DESKTOP_DRAFT_USER, &kind, &scope_id)
    {
        Ok(Some(row)) => {
            (StatusCode::OK, Json(json!({ "draft": draft_json(&row) }))).into_response()
        }
        Ok(None) => (StatusCode::OK, Json(json!({ "draft": empty_draft_json() }))).into_response(),
        Err(e) => drafts_internal_err(e),
    }
}

async fn save_draft(
    State(rt): State<AppState>,
    Path((kind, scope_id)): Path<(String, String)>,
    Json(body): Json<SaveDraftBody>,
) -> Response {
    if let Err(rejection) = validate_draft_kind(&kind) {
        return rejection.into_response();
    }
    match rt.store.save_desktop_draft(DesktopDraftSave {
        user_id: DESKTOP_DRAFT_USER,
        kind: &kind,
        scope_id: &scope_id,
        text: &body.text,
        scope: &body.scope,
        continue_task_id: body.continue_task_id.as_deref(),
        version: body.version,
        expected_version: body.expected_version,
    }) {
        Ok(DesktopDraftSaveOutcome::Ok(row)) => {
            (StatusCode::OK, Json(json!({ "draft": draft_json(&row) }))).into_response()
        }
        Ok(DesktopDraftSaveOutcome::Conflict(row)) => (
            StatusCode::CONFLICT,
            Json(json!({
                "code": "version_conflict",
                "message": "草稿已被其他设备更新，以服务端为准",
                "draft": draft_json(&row),
                "retryable": false
            })),
        )
            .into_response(),
        Err(e) => drafts_internal_err(e),
    }
}

#[derive(Debug, Deserialize)]
struct ClearDraftQuery {
    sent_version: i64,
}

async fn clear_draft(
    State(rt): State<AppState>,
    Path((kind, scope_id)): Path<(String, String)>,
    Query(q): Query<ClearDraftQuery>,
) -> Response {
    if let Err(rejection) = validate_draft_kind(&kind) {
        return rejection.into_response();
    }
    match rt.store.clear_desktop_draft_after_send(
        DESKTOP_DRAFT_USER,
        &kind,
        &scope_id,
        q.sent_version,
    ) {
        Ok(Some(row)) => {
            (StatusCode::OK, Json(json!({ "draft": draft_json(&row) }))).into_response()
        }
        Ok(None) => (StatusCode::OK, Json(json!({ "draft": empty_draft_json() }))).into_response(),
        Err(e) => drafts_internal_err(e),
    }
}

#[derive(Debug, Deserialize)]
struct MarkAssistantReadBody {
    message_ids: Vec<String>,
}

// ===== T-99 关联修正审计 =====

/// #397 P1（S-Agent 整合规则 4）：跨任务聚合只读投影。
/// 逐条带来源（conversation_id + task_id + updated_at），不做产物改写；
/// 未带执行者身份前与既有任务查询同口径（A7 落地时统一过滤，见 identity 方案 S2）。
#[derive(Deserialize)]
struct AggregateQuery {
    ids: Option<String>,
}

async fn aggregate_tasks(
    State(rt): State<AppState>,
    Extension(principal): Extension<Principal>,
    Query(q): Query<AggregateQuery>,
) -> Response {
    // #397 P2/S2b：聚合只投影调用者可见任务；他人任务与不存在任务同进 missing（不泄漏内容）。
    // （S1 落地时此处留有的「identity 方案 S2 落地时统一过滤」注记由本闸兑现。）
    let Some(raw) = q.ids.as_deref() else {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({"code": "invalid_request", "message": "ids 不能为空", "retryable": false})),
        )
            .into_response();
    };
    let mut ids: Vec<String> = raw
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    // 去重保序
    let mut seen = std::collections::HashSet::new();
    ids.retain(|id| seen.insert(id.clone()));
    if ids.is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({"code": "invalid_request", "message": "ids 不能为空", "retryable": false})),
        )
            .into_response();
    }
    if ids.len() > 50 {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({"code": "invalid_request", "message": "ids 上限 50", "retryable": false})),
        )
            .into_response();
    }
    let scope = principal.memory_scope();
    let mut items = Vec::with_capacity(ids.len());
    let mut missing = Vec::new();
    for id in &ids {
        // 归属闸：他人任务折入 missing（store.task_owner 已把孤儿折算 local）
        match rt.store.task_owner(id) {
            Ok(Some(owner)) if owner == scope => {}
            Ok(Some(_)) | Ok(None) => {
                missing.push(id.clone());
                continue;
            }
            Err(e) => return aggregate_internal_err(e),
        }
        match rt.store.get_task(id) {
            Ok(Some(t)) => {
                let (summary, artifacts, evidence_count) = match &t.result {
                    Some(r) => (
                        Some(r.summary.clone()),
                        r.artifacts
                            .iter()
                            .map(|a| json!({"name": a.name, "kind": a.kind}))
                            .collect::<Vec<_>>(),
                        r.evidence.len(),
                    ),
                    None => (None, vec![], 0),
                };
                items.push(json!({
                    "task_id": t.id,
                    // 来源链接：前端可直达任务详情（会话 + 任务 + 更新时间）
                    "conversation_id": t.conversation_id,
                    "updated_at": t.updated_at,
                    "goal": t.goal,
                    "status": t.status.as_str(),
                    "role": t.role.as_str(),
                    "summary": summary,
                    "artifacts": artifacts,
                    "evidence_count": evidence_count,
                }));
            }
            Ok(None) => missing.push(id.clone()),
            Err(e) => return aggregate_internal_err(e),
        }
    }
    (
        StatusCode::OK,
        Json(json!({"items": items, "missing": missing})),
    )
        .into_response()
}

fn aggregate_internal_err(e: anyhow::Error) -> Response {
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(json!({"code": "internal", "message": format!("{e:#}"), "retryable": true})),
    )
        .into_response()
}

fn link_audit_json(r: &DesktopTaskLinkAuditRow) -> serde_json::Value {
    json!({
        "id": r.id,
        "task_id": r.task_id,
        "source": r.source,
        "action": r.action,
        "created_at": r.created_at,
    })
}

#[derive(Debug, Deserialize)]
struct CreateLinkAuditBody {
    source: String,
    action: String,
}

async fn list_link_audits(State(rt): State<AppState>, Path(task_id): Path<String>) -> Response {
    match rt.store.list_desktop_task_link_audits(&task_id) {
        Ok(rows) => {
            let items: Vec<_> = rows.iter().map(link_audit_json).collect();
            (StatusCode::OK, Json(json!({ "items": items }))).into_response()
        }
        Err(e) => drafts_internal_err(e),
    }
}

async fn create_link_audit(
    State(rt): State<AppState>,
    Path(task_id): Path<String>,
    Json(body): Json<CreateLinkAuditBody>,
) -> Response {
    if body.action != "link" && body.action != "revoke" {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({
                "code": "invalid_request",
                "message": "action 必须为 link 或 revoke",
                "retryable": false
            })),
        )
            .into_response();
    }
    match rt
        .store
        .append_desktop_task_link_audit(&task_id, &body.source, &body.action)
    {
        Ok(row) => (
            StatusCode::OK,
            Json(json!({ "audit": link_audit_json(&row) })),
        )
            .into_response(),
        Err(e) => drafts_internal_err(e),
    }
}
async fn list_assistant_messages(
    State(rt): State<AppState>,
    Extension(principal): Extension<Principal>,
) -> Response {
    // M4（#361）：已读状态按调用者隔离；夹具头 x-desktop-principal 提供多用户测试口径，无头回退 local
    let user = principal.memory_scope();
    match rt.store.list_desktop_assistant_messages(&user) {
        Ok(rows) => {
            let items: Vec<_> = rows
                .iter()
                .map(|m| {
                    json!({
                        "id": m.id,
                        "kind": m.kind,
                        "title": m.title,
                        "body": m.body,
                        "source": m.source,
                        "created_at": m.created_at,
                        "task_id": m.task_id,
                        "read": m.read,
                    })
                })
                .collect();
            let unread_count = items.iter().filter(|i| i["read"] == false).count();
            (
                StatusCode::OK,
                Json(json!({ "items": items, "unread_count": unread_count })),
            )
                .into_response()
        }
        Err(e) => assistant_internal_err(e),
    }
}

fn assistant_internal_err(e: anyhow::Error) -> Response {
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(json!({ "code": "internal", "message": format!("{e:#}"), "retryable": true })),
    )
        .into_response()
}

async fn get_assistant_reads(
    State(rt): State<AppState>,
    Extension(principal): Extension<Principal>,
) -> Response {
    let user = principal.memory_scope();
    match rt.store.list_desktop_assistant_read_ids(&user) {
        Ok(mut read_ids) => {
            read_ids.sort();
            (StatusCode::OK, Json(json!({ "read_ids": read_ids }))).into_response()
        }
        Err(e) => assistant_internal_err(e),
    }
}

async fn mark_assistant_reads(
    State(rt): State<AppState>,
    Extension(principal): Extension<Principal>,
    Json(body): Json<MarkAssistantReadBody>,
) -> Response {
    let user = principal.memory_scope();
    let ids: Vec<String> = body
        .message_ids
        .into_iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    if ids.is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({
                "code": "invalid_request",
                "message": "message_ids 不能为空",
                "retryable": false
            })),
        )
            .into_response();
    }
    match rt.store.mark_desktop_assistant_reads(&user, &ids) {
        Ok((read_ids, newly_marked)) => (
            StatusCode::OK,
            Json(json!({
                "read_ids": read_ids,
                "newly_marked": newly_marked,
            })),
        )
            .into_response(),
        Err(e) => assistant_internal_err(e),
    }
}

/// 夹具投递请求体：与 `an_runtime::private_chat::Candidate` 同字段。
#[derive(Deserialize)]
struct DeliverPrivateChatBody {
    id: String,
    title: String,
    reason: String,
    agent_id: String,
    task_id: Option<String>,
    priority: u8,
    unverified: bool,
}

/// 测试夹具：把一条候选投递到私聊（助理消息流）。仅 `test_fixtures` 时挂载。
async fn deliver_private_chat_fixture(
    State(rt): State<AppState>,
    Json(b): Json<DeliverPrivateChatBody>,
) -> Response {
    let c = an_runtime::private_chat::Candidate {
        id: b.id,
        reason: b.reason,
        title: b.title,
        agent_id: b.agent_id,
        task_id: b.task_id,
        priority: b.priority,
        unverified: b.unverified,
    };
    match an_runtime::private_chat::deliver(&rt.store, &c) {
        Ok(created) => (StatusCode::OK, Json(json!({ "created": created }))).into_response(),
        Err(e) => assistant_internal_err(e),
    }
}

async fn reset_assistant_read_fixture(
    State(rt): State<AppState>,
    Extension(principal): Extension<Principal>,
) -> Response {
    let user = principal.memory_scope();
    match rt.store.reset_desktop_assistant_reads(&user) {
        Ok(()) => (StatusCode::OK, Json(json!({ "ok": true, "reset": true }))).into_response(),
        Err(e) => assistant_internal_err(e),
    }
}

#[derive(Debug, Deserialize)]
struct EvidenceViewQuery {
    view: Option<String>,
}

#[derive(Debug, Deserialize)]
struct EvidenceSearchQuery {
    q: Option<String>,
}

#[derive(Debug, Deserialize)]
struct RevokeEvidenceBody {
    principal_id: String,
}

async fn list_evidence(
    State(rt): State<AppState>,
    Path(task_id): Path<String>,
    Extension(principal): Extension<Principal>,
) -> Response {
    let principal = principal.acl_principal();
    match rt.store.list_desktop_evidence_for(&task_id, &principal) {
        Ok(items) => (
            StatusCode::OK,
            Json(json!({ "principal": principal, "evidence": items })),
        )
            .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "code": "internal", "message": format!("{e:#}"), "retryable": true })),
        )
            .into_response(),
    }
}

/// 证据访问被拒的统一 403 响应（A7：不泄漏存在性与内容）。
fn evidence_forbidden() -> axum::response::Response {
    (
        StatusCode::FORBIDDEN,
        Json(json!({
            "code": "forbidden",
            "message": "无权访问该证据",
            "retryable": false
        })),
    )
        .into_response()
}

async fn get_evidence(
    State(rt): State<AppState>,
    Path(id): Path<String>,
    Query(q): Query<EvidenceViewQuery>,
    Extension(principal): Extension<Principal>,
) -> Response {
    // #397 P2/S2a：统一授权入口（范围闸门 read + 证据授权表）；夹具默认全量 scope，
    // 判定结果与既有 `get_desktop_evidence_for` 的 Forbidden 一致（纵深防御）。
    if authz::authorize(
        &principal,
        identity::Scope::Read,
        &authz::Resource::Evidence(id.clone()),
        rt.store.as_ref(),
    ) == authz::Decision::Deny
    {
        return evidence_forbidden();
    }
    let principal = principal.acl_principal();
    let view = q.view.as_deref().unwrap_or("summary");
    match rt.store.get_desktop_evidence_for(&id, &principal, view) {
        Ok(DesktopEvidenceAccess::Allowed(ev)) => (
            StatusCode::OK,
            Json(json!({ "principal": principal, "evidence": ev })),
        )
            .into_response(),
        Ok(DesktopEvidenceAccess::Forbidden) => evidence_forbidden(),
        Ok(DesktopEvidenceAccess::SourceUnavailable(meta)) => (
            StatusCode::GONE,
            Json(json!({
                "code": "source_unavailable",
                "message": meta.error_message,
                "retryable": false,
                "evidence_id": meta.id,
                "status": meta.status
            })),
        )
            .into_response(),
        Ok(DesktopEvidenceAccess::NotFound) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "code": "not_found", "message": "证据不存在", "retryable": false })),
        )
            .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "code": "internal", "message": format!("{e:#}"), "retryable": true })),
        )
            .into_response(),
    }
}

async fn search_evidence(
    State(rt): State<AppState>,
    Query(q): Query<EvidenceSearchQuery>,
    Extension(principal): Extension<Principal>,
) -> Response {
    let principal = principal.acl_principal();
    match rt
        .store
        .search_desktop_evidence_for(&principal, q.q.as_deref().unwrap_or(""))
    {
        Ok(items) => (
            StatusCode::OK,
            Json(json!({ "principal": principal, "evidence": items })),
        )
            .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "code": "internal", "message": format!("{e:#}"), "retryable": true })),
        )
            .into_response(),
    }
}

async fn revoke_evidence(
    State(rt): State<AppState>,
    Path(id): Path<String>,
    Extension(principal): Extension<Principal>,
    Json(body): Json<RevokeEvidenceBody>,
) -> Response {
    // #397 P2/S2a：撤权是 manage 动作，走统一授权入口（夹具默认全量 scope，行为兼容；
    // scope 收紧后此处成为闸门）。
    if authz::authorize(
        &principal,
        identity::Scope::Manage,
        &authz::Resource::Evidence(id.clone()),
        rt.store.as_ref(),
    ) == authz::Decision::Deny
    {
        return evidence_forbidden();
    }
    if body.principal_id.trim().is_empty() {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({
                "code": "bad_request",
                "message": "principal_id 不能为空",
                "retryable": false
            })),
        )
            .into_response();
    }
    match rt
        .store
        .revoke_desktop_evidence_grant(&id, body.principal_id.trim())
    {
        Ok(true) => {
            // #397 P2/S3（契约 A7 下半）：撤回信号上现有事件总线——订阅的读模型/界面
            // 据此失效缓存与预览；事件归属该证据任务的会话（任务缺失时归 local 可见）。
            let task_id = rt
                .store
                .desktop_evidence_task(&id)
                .ok()
                .flatten()
                .unwrap_or_default();
            let conversation_id = rt
                .store
                .get_task(&task_id)
                .ok()
                .flatten()
                .map(|t| t.conversation_id)
                .unwrap_or_default();
            tracing::info!(
                event = "identity.evidence_revoked",
                evidence = %id,
                conv_id = %conversation_id,
                task_id = %task_id,
                principal = %body.principal_id.trim(),
                operator = %principal.memory_scope(),
                "证据授权已撤回（只记 id 与归属，不记正文）"
            );
            rt.bus.publish(TaskEvent {
                id: an_core::new_id("evt"),
                conversation_id,
                task_id: if task_id.is_empty() {
                    None
                } else {
                    Some(task_id)
                },
                kind: an_core::EventKind::StatusChanged,
                status: None,
                message: format!(
                    "证据授权已撤回：{id}（操作者 {}）",
                    principal.memory_scope()
                ),
                stream_id: None,
                created_at: now(),
            });
            (
                StatusCode::OK,
                Json(json!({
                    "revoked": true,
                    "evidence_id": id,
                    "principal_id": body.principal_id.trim()
                })),
            )
                .into_response()
        }
        Ok(false) => (
            StatusCode::NOT_FOUND,
            Json(json!({
                "code": "not_found",
                "message": "授权记录不存在",
                "retryable": false
            })),
        )
            .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "code": "internal", "message": format!("{e:#}"), "retryable": true })),
        )
            .into_response(),
    }
}

#[derive(Debug, Deserialize)]
struct DecideApprovalBody {
    decision: String,
    expected_revision: i64,
}

#[derive(Debug, Deserialize)]
struct BumpApprovalBody {
    params: String,
}

#[derive(Debug, Deserialize)]
struct ExecuteApprovalBody {
    expected_revision: i64,
    #[serde(default)]
    force_unknown: bool,
}

#[derive(Debug, Deserialize)]
struct MuteAttentionBody {
    mute_ordinary: bool,
}

#[derive(Debug, Deserialize)]
struct PostAttentionBody {
    kind: String,
    title: String,
    body: String,
    #[serde(default)]
    task_id: Option<String>,
}

async fn get_approval(State(rt): State<AppState>, Path(task_id): Path<String>) -> Response {
    match rt.store.get_or_create_desktop_approval(&task_id) {
        Ok(a) => (StatusCode::OK, Json(json!({ "approval": a }))).into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "code": "internal", "message": format!("{e:#}"), "retryable": true })),
        )
            .into_response(),
    }
}

async fn reset_approval(State(rt): State<AppState>, Path(task_id): Path<String>) -> Response {
    match rt.store.reset_desktop_approval(&task_id) {
        Ok(a) => (StatusCode::OK, Json(json!({ "approval": a }))).into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "code": "internal", "message": format!("{e:#}"), "retryable": true })),
        )
            .into_response(),
    }
}

async fn decide_approval(
    State(rt): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<DecideApprovalBody>,
) -> Response {
    match rt.store.decide_desktop_approval(
        &id,
        body.decision.trim(),
        body.expected_revision,
        "supervisor",
    ) {
        Ok(DesktopApprovalDecideOutcome::Ok(a)) => {
            (StatusCode::OK, Json(json!({ "approval": a }))).into_response()
        }
        Ok(DesktopApprovalDecideOutcome::RevisionConflict(a)) => (
            StatusCode::CONFLICT,
            Json(json!({
                "code": "revision_conflict",
                "message": "方案版本已变更，原审批失效，请重新确认",
                "approval": a,
                "retryable": false
            })),
        )
            .into_response(),
        Ok(DesktopApprovalDecideOutcome::NotFound) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "code": "not_found", "message": "审批不存在", "retryable": false })),
        )
            .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "code": "internal", "message": format!("{e:#}"), "retryable": true })),
        )
            .into_response(),
    }
}

async fn bump_approval(
    State(rt): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<BumpApprovalBody>,
) -> Response {
    match rt.store.bump_desktop_approval(&id, body.params.trim()) {
        Ok(Some(a)) => (StatusCode::OK, Json(json!({ "approval": a }))).into_response(),
        Ok(None) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "code": "not_found", "message": "审批不存在", "retryable": false })),
        )
            .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "code": "internal", "message": format!("{e:#}"), "retryable": true })),
        )
            .into_response(),
    }
}

async fn execute_approval(
    State(rt): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<ExecuteApprovalBody>,
) -> Response {
    match rt
        .store
        .execute_desktop_approval(&id, body.expected_revision, body.force_unknown)
    {
        Ok(DesktopApprovalExecuteOutcome::Ok(a)) => {
            (StatusCode::OK, Json(json!({ "approval": a }))).into_response()
        }
        Ok(DesktopApprovalExecuteOutcome::RevisionConflict(a)) => (
            StatusCode::CONFLICT,
            Json(json!({
                "code": "revision_conflict",
                "message": "方案版本已变更，原审批失效，请重新确认",
                "approval": a,
                "retryable": false
            })),
        )
            .into_response(),
        Ok(DesktopApprovalExecuteOutcome::Forbidden(a)) => {
            let msg = if a.status == "rejected" || a.status == "expired" {
                "审批已拒绝或过期，不能执行"
            } else {
                "尚未批准，不能执行"
            };
            (
                StatusCode::FORBIDDEN,
                Json(json!({
                    "code": "forbidden",
                    "message": msg,
                    "approval": a,
                    "retryable": false
                })),
            )
                .into_response()
        }
        Ok(DesktopApprovalExecuteOutcome::NotFound) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "code": "not_found", "message": "审批不存在", "retryable": false })),
        )
            .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "code": "internal", "message": format!("{e:#}"), "retryable": true })),
        )
            .into_response(),
    }
}

async fn ack_approval_unknown(State(rt): State<AppState>, Path(id): Path<String>) -> Response {
    match rt.store.ack_desktop_approval_unknown(&id) {
        Ok(Some(a)) => (StatusCode::OK, Json(json!({ "approval": a }))).into_response(),
        Ok(None) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "code": "not_found", "message": "审批不存在", "retryable": false })),
        )
            .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "code": "internal", "message": format!("{e:#}"), "retryable": true })),
        )
            .into_response(),
    }
}

async fn expire_approval(State(rt): State<AppState>, Path(id): Path<String>) -> Response {
    match rt.store.expire_desktop_approval(&id) {
        Ok(Some(a)) => (StatusCode::OK, Json(json!({ "approval": a }))).into_response(),
        Ok(None) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "code": "not_found", "message": "审批不存在", "retryable": false })),
        )
            .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "code": "internal", "message": format!("{e:#}"), "retryable": true })),
        )
            .into_response(),
    }
}

async fn list_attention(State(rt): State<AppState>) -> Response {
    let mute = match rt.store.get_desktop_attention_mute("local") {
        Ok(m) => m,
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "code": "internal", "message": format!("{e:#}"), "retryable": true })),
            )
                .into_response();
        }
    };
    match rt.store.list_desktop_attention() {
        Ok(items) => (
            StatusCode::OK,
            Json(json!({ "mute_ordinary": mute, "items": items })),
        )
            .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "code": "internal", "message": format!("{e:#}"), "retryable": true })),
        )
            .into_response(),
    }
}

async fn post_attention(
    State(rt): State<AppState>,
    Json(body): Json<PostAttentionBody>,
) -> Response {
    let kind = body.kind.trim();
    if !matches!(kind, "ordinary" | "digest" | "urgent") {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({
                "code": "bad_request",
                "message": "kind 须为 ordinary|digest|urgent",
                "retryable": false
            })),
        )
            .into_response();
    }
    match rt.store.enqueue_desktop_attention(
        "local",
        kind,
        body.title.trim(),
        body.body.trim(),
        body.task_id.as_deref(),
    ) {
        Ok((delivered, item)) => (
            StatusCode::OK,
            Json(json!({ "delivered": delivered, "item": item })),
        )
            .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "code": "internal", "message": format!("{e:#}"), "retryable": true })),
        )
            .into_response(),
    }
}

async fn mute_attention(
    State(rt): State<AppState>,
    Json(body): Json<MuteAttentionBody>,
) -> Response {
    match rt
        .store
        .set_desktop_attention_mute("local", body.mute_ordinary)
    {
        Ok(()) => (
            StatusCode::OK,
            Json(json!({ "mute_ordinary": body.mute_ordinary })),
        )
            .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "code": "internal", "message": format!("{e:#}"), "retryable": true })),
        )
            .into_response(),
    }
}

async fn dismiss_attention(State(rt): State<AppState>, Path(id): Path<String>) -> Response {
    match rt.store.dismiss_desktop_attention(&id) {
        Ok(()) => (StatusCode::OK, Json(json!({ "dismissed": true }))).into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "code": "internal", "message": format!("{e:#}"), "retryable": true })),
        )
            .into_response(),
    }
}

#[derive(Debug, Deserialize)]
struct VoicePermissionBody {
    permission: String,
}

#[derive(Debug, Deserialize)]
struct VoicePartialBody {
    text: String,
}

#[derive(Debug, Deserialize)]
struct VoiceFinalizeBody {
    text: String,
    #[serde(default = "default_true")]
    link_task: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Deserialize)]
struct VoiceTextBody {
    text: String,
}

#[derive(Debug, Deserialize)]
struct VoiceShareBody {
    share: bool,
}

#[derive(Debug, Deserialize)]
struct HandoffDraftBody {
    device: String,
    text: String,
}

#[derive(Debug, Deserialize)]
struct HandoffResolveBody {
    chosen: String,
}

#[derive(Debug, Deserialize)]
struct HandoffShareBody {
    share: bool,
}

fn voice_ok(r: anyhow::Result<Option<an_runtime::store::DesktopVoiceSession>>) -> Response {
    match r {
        Ok(Some(s)) => (StatusCode::OK, Json(json!({ "session": s }))).into_response(),
        Ok(None) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "code": "not_found", "message": "语音会话不存在", "retryable": false })),
        )
            .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "code": "internal", "message": format!("{e:#}"), "retryable": true })),
        )
            .into_response(),
    }
}

fn handoff_ok(r: anyhow::Result<Option<an_runtime::store::DesktopHandoff>>) -> Response {
    match r {
        Ok(Some(h)) => (StatusCode::OK, Json(json!({ "handoff": h }))).into_response(),
        Ok(None) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "code": "not_found", "message": "跨端状态不存在", "retryable": false })),
        )
            .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "code": "internal", "message": format!("{e:#}"), "retryable": true })),
        )
            .into_response(),
    }
}

async fn get_voice(State(rt): State<AppState>, Path(task_id): Path<String>) -> Response {
    match rt.store.get_or_create_desktop_voice(&task_id) {
        Ok(s) => (StatusCode::OK, Json(json!({ "session": s }))).into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "code": "internal", "message": format!("{e:#}"), "retryable": true })),
        )
            .into_response(),
    }
}

async fn reset_voice(State(rt): State<AppState>, Path(task_id): Path<String>) -> Response {
    match rt.store.reset_desktop_voice(&task_id) {
        Ok(s) => (StatusCode::OK, Json(json!({ "session": s }))).into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "code": "internal", "message": format!("{e:#}"), "retryable": true })),
        )
            .into_response(),
    }
}

async fn voice_permission(
    State(rt): State<AppState>,
    Path(task_id): Path<String>,
    Json(body): Json<VoicePermissionBody>,
) -> Response {
    voice_ok(
        rt.store
            .set_desktop_voice_permission(&task_id, body.permission.trim()),
    )
}

async fn voice_start(State(rt): State<AppState>, Path(task_id): Path<String>) -> Response {
    voice_ok(rt.store.start_desktop_voice(&task_id))
}

async fn voice_partial(
    State(rt): State<AppState>,
    Path(task_id): Path<String>,
    Json(body): Json<VoicePartialBody>,
) -> Response {
    voice_ok(rt.store.set_desktop_voice_partial(&task_id, &body.text))
}

async fn voice_finalize(
    State(rt): State<AppState>,
    Path(task_id): Path<String>,
    Json(body): Json<VoiceFinalizeBody>,
) -> Response {
    voice_ok(
        rt.store
            .finalize_desktop_voice(&task_id, &body.text, body.link_task),
    )
}

async fn voice_play(State(rt): State<AppState>, Path(task_id): Path<String>) -> Response {
    voice_ok(rt.store.play_desktop_voice(&task_id))
}

async fn voice_barge(State(rt): State<AppState>, Path(task_id): Path<String>) -> Response {
    voice_ok(rt.store.barge_desktop_voice(&task_id))
}

async fn voice_offline(State(rt): State<AppState>, Path(task_id): Path<String>) -> Response {
    voice_ok(rt.store.offline_desktop_voice(&task_id))
}

async fn voice_as_text(
    State(rt): State<AppState>,
    Path(task_id): Path<String>,
    Json(body): Json<VoiceTextBody>,
) -> Response {
    voice_ok(rt.store.voice_continue_as_text(&task_id, &body.text))
}

async fn voice_share(
    State(rt): State<AppState>,
    Path(task_id): Path<String>,
    Json(body): Json<VoiceShareBody>,
) -> Response {
    voice_ok(rt.store.set_desktop_voice_share(&task_id, body.share))
}

async fn get_handoff(State(rt): State<AppState>, Path(task_id): Path<String>) -> Response {
    match rt.store.get_or_create_desktop_handoff(&task_id) {
        Ok(h) => (StatusCode::OK, Json(json!({ "handoff": h }))).into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "code": "internal", "message": format!("{e:#}"), "retryable": true })),
        )
            .into_response(),
    }
}

async fn reset_handoff(State(rt): State<AppState>, Path(task_id): Path<String>) -> Response {
    match rt.store.reset_desktop_handoff(&task_id) {
        Ok(h) => (StatusCode::OK, Json(json!({ "handoff": h }))).into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "code": "internal", "message": format!("{e:#}"), "retryable": true })),
        )
            .into_response(),
    }
}

async fn handoff_draft(
    State(rt): State<AppState>,
    Path(task_id): Path<String>,
    Json(body): Json<HandoffDraftBody>,
) -> Response {
    handoff_ok(
        rt.store
            .write_desktop_handoff_draft(&task_id, body.device.trim(), &body.text),
    )
}

async fn handoff_resolve(
    State(rt): State<AppState>,
    Path(task_id): Path<String>,
    Json(body): Json<HandoffResolveBody>,
) -> Response {
    handoff_ok(
        rt.store
            .resolve_desktop_handoff(&task_id, body.chosen.trim()),
    )
}

async fn handoff_share_voice(
    State(rt): State<AppState>,
    Path(task_id): Path<String>,
    Json(body): Json<HandoffShareBody>,
) -> Response {
    handoff_ok(
        rt.store
            .set_desktop_handoff_voice_shared(&task_id, body.share),
    )
}

const RESUME_TASK_A: &str = "TASK-2026-018";
const RESUME_TASK_B: &str = "TASK-2026-021";

#[derive(Debug, Deserialize)]
struct ResumeFixtureBody {
    #[serde(default)]
    conversation_id: Option<String>,
}

fn publish_resume_event(
    rt: &Runtime,
    conversation_id: &str,
    task_id: &str,
    id: &str,
    kind: an_core::EventKind,
    status: Option<an_core::TaskStatus>,
    message: &str,
) {
    rt.bus.publish(an_core::TaskEvent {
        id: id.into(),
        conversation_id: conversation_id.into(),
        task_id: Some(task_id.into()),
        kind,
        status,
        message: message.into(),
        stream_id: None,
        created_at: an_core::now(),
    });
}

/// fixture：种子双任务（A running / B waiting→NeedsHuman），返回 conversation_id。
async fn resume_fixture_seed(State(rt): State<AppState>) -> Response {
    let conv = match rt.store.create_conversation("SMT-03 Resume fixture") {
        Ok(c) => c,
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "code": "internal", "message": format!("{e:#}"), "retryable": true })),
            )
                .into_response();
        }
    };
    let cid = conv.id;
    // T-95/FIX-C（H4）：事件编号每次生成，不得写死——重复 seed 的主键冲突会整批回滚真实事件
    let ev_a = an_core::new_id("evt");
    let ev_b = an_core::new_id("evt");
    publish_resume_event(
        &rt,
        &cid,
        RESUME_TASK_A,
        &ev_a,
        an_core::EventKind::StatusChanged,
        Some(an_core::TaskStatus::Running),
        "采集中",
    );
    publish_resume_event(
        &rt,
        &cid,
        RESUME_TASK_B,
        &ev_b,
        an_core::EventKind::StatusChanged,
        Some(an_core::TaskStatus::NeedsHuman),
        "等待补充范围",
    );
    rt.store.flush_events();
    (
        StatusCode::OK,
        Json(json!({
            "conversation_id": cid,
            "after_cursor": ev_b,
            "event_ids": [ev_a, ev_b],
            "task_a": RESUME_TASK_A,
            "task_b": RESUME_TASK_B,
            "runs": [
                {
                    "task_id": RESUME_TASK_A,
                    "status": "running",
                    "progress": "采集中",
                    "version": 1
                },
                {
                    "task_id": RESUME_TASK_B,
                    "status": "waiting_input",
                    "progress": "等待补充范围",
                    "version": 1
                }
            ]
        })),
    )
        .into_response()
}

/// fixture：断线重放 A（含重复 event_id）；依赖已有 conversation_id。
async fn resume_fixture_replay_a(
    State(rt): State<AppState>,
    Json(body): Json<ResumeFixtureBody>,
) -> Response {
    let Some(cid) = body
        .conversation_id
        .as_ref()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
    else {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({
                "code": "bad_request",
                "message": "conversation_id 必填",
                "retryable": false
            })),
        )
            .into_response();
    };
    if rt.store.get_conversation(&cid).ok().flatten().is_none() {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({
                "code": "not_found",
                "message": "会话不存在",
                "retryable": false
            })),
        )
            .into_response();
    }
    // 两个唯一 event_id；重复去重由 SSE/客户端保证（events.id 主键不可二次插入）
    publish_resume_event(
        &rt,
        &cid,
        RESUME_TASK_A,
        &an_core::new_id("evt"),
        an_core::EventKind::Progress,
        Some(an_core::TaskStatus::Running),
        "采集 40%",
    );
    publish_resume_event(
        &rt,
        &cid,
        RESUME_TASK_A,
        &an_core::new_id("evt"),
        an_core::EventKind::Progress,
        Some(an_core::TaskStatus::Running),
        "采集 80%",
    );
    rt.store.flush_events();
    (
        StatusCode::OK,
        Json(json!({ "ok": true, "conversation_id": cid })),
    )
        .into_response()
}

/// fixture：B 补充输入后继续 running。
async fn resume_fixture_continue_b(
    State(rt): State<AppState>,
    Json(body): Json<ResumeFixtureBody>,
) -> Response {
    let Some(cid) = body
        .conversation_id
        .as_ref()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
    else {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({
                "code": "bad_request",
                "message": "conversation_id 必填",
                "retryable": false
            })),
        )
            .into_response();
    };
    if rt.store.get_conversation(&cid).ok().flatten().is_none() {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({
                "code": "not_found",
                "message": "会话不存在",
                "retryable": false
            })),
        )
            .into_response();
    }
    publish_resume_event(
        &rt,
        &cid,
        RESUME_TASK_B,
        &an_core::new_id("evt"),
        an_core::EventKind::StatusChanged,
        Some(an_core::TaskStatus::Running),
        "已补充：限定 Line-B 批次",
    );
    rt.store.flush_events();
    (
        StatusCode::OK,
        Json(json!({ "ok": true, "conversation_id": cid })),
    )
        .into_response()
}

fn envelope_from_cursor(item: &DesktopEventCursor) -> DesktopEventEnvelope {
    envelope_from_task_event(&item.event)
}

fn envelope_from_task_event(ev: &an_core::TaskEvent) -> DesktopEventEnvelope {
    DesktopEventEnvelope {
        event_id: ev.id.clone(),
        cursor: ev.id.clone(),
        conversation_id: ev.conversation_id.clone(),
        task_id: ev.task_id.clone(),
        kind: ev.kind,
        status: ev.status,
        message: ev.message.clone(),
        stream_id: ev.stream_id.clone(),
        created_at: ev.created_at.clone(),
    }
}

fn to_response(rec: &DesktopRequestRecord, replayed: bool) -> AcceptResponse {
    AcceptResponse {
        request_id: rec.request_id.clone(),
        message_id: rec.message_id.clone(),
        status: rec.status.clone(),
        task_id: rec.task_id.clone(),
        dispatch_count: rec.dispatch_count,
        replayed,
    }
}
