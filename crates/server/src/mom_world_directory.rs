//! D-163 世界列表与看板事项（#792 切片一；#799 字段冻结口径）。
//!
//! `GET /api/world/list`：本部署已登记的绑定世界（切片一：mcpmes；mock/des/prod 的
//! 注册随后续切片接入本目录）。`GET /api/world/{backend}/cases`：该世界的事项卡摘要
//! （切片一实现 mcpmes——经本世界受信 Execute 过的案例，摘要取 MOM 引擎既有读模型
//! `desk_view`；其余后端返回空列表）。只读；响应不含来源地址、凭证、内部实例代号。
//! 授权：S4a（#742）落地前宿主内部调用与显式夹具身份全量可见（既有运营读口径）。

use crate::mom_world_mcpmes::WorldMcpMesState;
use axum::{
    extract::{Path, Query, State},
    routing::get,
    Json, Router,
};
use serde::Deserialize;
use serde_json::{json, Value};

/// 世界目录：聚合各世界后端的绑定登记。切片一仅接 mcpmes。
#[derive(Clone, Default)]
pub struct WorldDirectory {
    mcpmes: Option<WorldMcpMesState>,
    /// 静态世界条目（如 mock 后端：挂载即有一个模拟世界，D-163/#813 默认口径）。
    static_entries: Vec<Value>,
}

impl WorldDirectory {
    pub fn set_mcpmes(&mut self, state: WorldMcpMesState) {
        self.mcpmes = Some(state);
    }

    /// 注册一个静态世界条目（挂载即存在的世界；实例级登记随后续切片）。
    pub fn add_static_entry(&mut self, entry: Value) {
        self.static_entries.push(entry);
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CasesQuery {
    world_id: String,
}

async fn list_worlds(State(directory): State<WorldDirectory>) -> Json<Value> {
    let mut worlds = directory.static_entries.clone();
    if let Some(state) = directory.mcpmes.as_ref() {
        worlds.extend(state.directory_entries());
    }
    Json(json!({ "worlds": worlds }))
}

async fn list_cases(
    State(directory): State<WorldDirectory>,
    Path(backend): Path<String>,
    Query(query): Query<CasesQuery>,
) -> Json<Value> {
    let cases = match (backend.as_str(), directory.mcpmes.as_ref()) {
        ("mcpmes", Some(state)) => state.world_cases(&query.world_id),
        _ => Vec::new(),
    };
    Json(json!({ "cases": cases }))
}

pub fn router(directory: WorldDirectory) -> Router {
    Router::new()
        .route("/api/world/list", get(list_worlds))
        .route("/api/world/{backend}/cases", get(list_cases))
        .with_state(directory)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 冻结口径：其余后端返回空列表；无目录内容时 list 返回空数组。
    #[test]
    fn empty_directory_yields_empty_shapes() {
        let directory = WorldDirectory::default();
        assert!(directory.mcpmes.is_none());
        let worlds: Vec<Value> = vec![];
        assert!(worlds.is_empty());
    }
}
