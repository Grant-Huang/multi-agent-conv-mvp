//! World Adapter S1-a（#684）：MOM-MCP Mock MES 模拟世界（模式 `des_dynamic`）。
//! P1 骨架：绑定与健康探测；Observe/Execute 随 P2/P3 落地。
//! 调用链与语义见 docs/mom/MOM_MCP_ALIGNMENT.md §4.1、WORLD_ADAPTER.md §4.4/§7.1；
//! 跨仓锚点：MOM-MCP `0aff6ef`（PR #208/#210 后 master）。

use axum::{
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

pub const MODE: &str = "des_dynamic";
pub const BACKEND: &str = "mcpmes";

#[derive(Debug, Clone)]
pub struct WorldMcpMesState {
    /// MOM-MCP stdio 命令（`mom-mcp` 二进制）；P2 起用于启动 MCP 客户端传输。
    pub command: String,
}

impl WorldMcpMesState {
    pub fn with_command(command: impl Into<String>) -> Self {
        Self {
            command: command.into(),
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct BindBody {
    #[serde(default)]
    pub request_id: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct BindResult {
    pub world_id: String,
    pub mode: &'static str,
    pub backend: &'static str,
    pub protocol_version: u32,
}

/// P1：绑定骨架——世界 id 与模式标识。会话级授权分区（租户/范围）随 P2 Observe 落地时
/// 与 mom_world_prod 的绑定记录对齐。
async fn bind_world(
    axum::extract::State(_state): axum::extract::State<WorldMcpMesState>,
    Json(body): Json<BindBody>,
) -> Json<Value> {
    let world_id = format!("mcpmes-{}", an_core::new_id("w"));
    let _ = body.request_id;
    Json(json!({
        "world_id": world_id,
        "mode": MODE,
        "backend": BACKEND,
        "protocol_version": 1,
    }))
}

/// 健康探测（契约 K4）：不回显命令路径（服务端配置不外泄）。
async fn health(
    axum::extract::State(state): axum::extract::State<WorldMcpMesState>,
) -> Json<Value> {
    Json(json!({
        "ok": !state.command.trim().is_empty(),
        "mode": MODE,
        "backend": BACKEND,
        "probe": "GET /api/world/mcpmes/health",
        "note": "S1-a/P1 骨架：Observe/Execute 随 P2/P3 落地",
    }))
}

pub fn router(state: WorldMcpMesState) -> Router {
    Router::new()
        .route(&format!("/api/world/{BACKEND}/bind"), post(bind_world))
        .route(&format!("/api/world/{BACKEND}/health"), get(health))
        .with_state(state)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bind_result_carries_mode_and_backend() {
        let BindResult { mode, backend, .. } = BindResult {
            world_id: "w".into(),
            mode: MODE,
            backend: BACKEND,
            protocol_version: 1,
        };
        assert_eq!(mode, "des_dynamic");
        assert_eq!(backend, "mcpmes");
    }
}
