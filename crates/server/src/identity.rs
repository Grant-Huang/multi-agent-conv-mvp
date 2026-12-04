//! 服务端身份层（#397 P2/S1）——共享契约 [identity-and-approval](../../docs/contracts/identity-and-approval.md)
//! 的 A7 上半 + B1/B4 地基。
//!
//! 统一解析点：axum 中间件（[`inject`]，lib.rs 挂载时捕获 `desktop.test_fixtures`）
//! 按请求解析一次 [`Principal`] 注入 extensions，处理器从 extensions 取用——
//! 全仓不再各自读夹具头。
//!
//! - 夹具头 `x-desktop-principal` **仅在显式测试模式**（`test_fixtures = true`）时生效（B4）；
//! - 生产模式**不采信**夹具头：按本机默认身份（local）处理，行为与无头请求完全一致。
//!   选「不采信」而非 403：桌面 UI 正常模式也会随请求发送该头
//!   （`web/src/desktop/principalStore.ts`），硬 403 会打断正常使用；
//!   不采信同样使生产身份不受客户端控制，且夹具证据授权本就同时播给 local。
//! - 真人（[`PrincipalKind::Real`]）在 S1 阶段只有本机默认一种来源；S4（真实登录，
//!   另立项，契约「待决定 1」）落地时在此层增加浏览器会话解析（HttpOnly cookie +
//!   Origin 校验，B1），夹具身份迁移方案届时另定。
//!
//! 兼容口径：既有端点的响应投影不变（[`Principal::memory_scope`] 无头回退 `local`；
//! 既有 ACL / 记忆作用域用例不放松；#658 起 ACL 端点无头/Real 身份统一按 `local` 判断。）

use axum::extract::Request;
use axum::http::HeaderMap;
use axum::middleware::Next;
use axum::response::Response;

/// 夹具身份请求头（桌面端多用户测试口径；生产模式不采信）。
pub const FIXTURE_HEADER: &str = "x-desktop-principal";

/// 本机默认身份 id（与 `session_materials::LOCAL_USER` 同值；语义：桌面本机所有者）。
pub const LOCAL_ID: &str = "local";

/// 身份来源类别。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrincipalKind {
    /// 测试夹具身份（来自夹具头；仅测试模式；B4：界面与记录标明「测试身份」）。
    Fixture,
    /// 真人身份（S1 仅有本机默认；S4 起由浏览器会话解析）。
    Real,
}

/// 授权范围（#397 P2/S2a 契约化，2026-12-03 用户批准）：read=读模型查询；
/// approve=审批/确认类动作；manage=撤权/配置等管理动作。
/// 夹具与本机默认身份默认全量（行为兼容）；真实 scope 差异随 S4 登录与组织模型落地。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    Read,
    Approve,
    Manage,
}

/// 全量范围（默认授予）。
pub const ALL_SCOPES: [Scope; 3] = [Scope::Read, Scope::Approve, Scope::Manage];

/// 已解析的调用者身份。
#[derive(Debug, Clone)]
pub struct Principal {
    pub id: String,
    pub kind: PrincipalKind,
    /// 持有的授权范围（`authz` 范围闸门依据）。
    pub scopes: Vec<Scope>,
    /// 组织范围（预留：第 5 线 REQ-03 / 5.4 组织读模型；S2a 恒 `None`）。
    pub org_scope: Option<String>,
}

impl Principal {
    fn local() -> Self {
        Principal {
            id: LOCAL_ID.to_string(),
            kind: PrincipalKind::Real,
            scopes: ALL_SCOPES.to_vec(),
            org_scope: None,
        }
    }

    fn fixture(id: &str) -> Self {
        Principal {
            id: id.to_string(),
            kind: PrincipalKind::Fixture,
            scopes: ALL_SCOPES.to_vec(),
            org_scope: None,
        }
    }

    pub fn has_scope(&self, scope: Scope) -> bool {
        self.scopes.contains(&scope)
    }

    /// 兼容投影：夹具身份返回夹具 id；本机默认身份返回端点历史默认。
    /// S2（授权范围与 A7 过滤）统一收口时移除。
    pub fn legacy_id(&self, real_default: &str) -> String {
        match self.kind {
            PrincipalKind::Fixture => self.id.clone(),
            PrincipalKind::Real => real_default.to_string(),
        }
    }

    /// 记忆 / 消息作用域端点的调用者 id（历史口径：无头回退 `local`）。
    pub fn memory_scope(&self) -> String {
        self.legacy_id(an_runtime::session_materials::LOCAL_USER)
    }

    /// 证据 ACL 端点的调用者 id。#658 起 Real 身份统一按本机默认（`local`）判断——
    /// 历史上的无头回退 `alice` 在 #656 清理种子授权后会把正式环境引向不存在的主体
    /// （单人应用决定 2026-12-04-agentone-single-user：默认身份统一 local）。
    pub fn acl_principal(&self) -> String {
        self.legacy_id(an_runtime::session_materials::LOCAL_USER)
    }

    pub fn is_fixture(&self) -> bool {
        self.kind == PrincipalKind::Fixture
    }
}

/// 统一解析：夹具头非空且测试模式开启 → 夹具身份；否则本机默认身份。
/// 生产模式遇到夹具头记一条 warn（不采信、不拒绝，见模块注释）。
pub fn resolve(headers: &HeaderMap, test_fixtures: bool) -> Principal {
    let header_id = headers
        .get(FIXTURE_HEADER)
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty());
    match header_id {
        Some(id) if test_fixtures => Principal::fixture(id),
        Some(_) => {
            tracing::warn!(
                event = "identity.fixture_dropped",
                "生产模式不采信 {} 夹具头，按本机默认身份处理",
                FIXTURE_HEADER
            );
            Principal::local()
        }
        None => Principal::local(),
    }
}

/// 中间件：每请求解析一次身份并注入 extensions（lib.rs 挂载，捕获 test_fixtures）。
pub async fn inject(request: Request, next: Next, test_fixtures: bool) -> Response {
    let principal = resolve(request.headers(), test_fixtures);
    let mut request = request;
    request.extensions_mut().insert(principal);
    next.run(request).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderMap;

    fn headers_with(value: &str) -> HeaderMap {
        let mut h = HeaderMap::new();
        h.insert(FIXTURE_HEADER, value.parse().unwrap());
        h
    }

    #[test]
    fn test_mode_parses_fixture_header() {
        let p = resolve(&headers_with("bob"), true);
        assert_eq!(p.id, "bob");
        assert_eq!(p.kind, PrincipalKind::Fixture);
        assert!(p.is_fixture());
        // 夹具投影：逐头解析
        assert_eq!(p.acl_principal(), "bob");
        assert_eq!(p.memory_scope(), "bob");
    }

    #[test]
    fn test_mode_without_header_falls_back_to_local() {
        let p = resolve(&HeaderMap::new(), true);
        assert_eq!(p.id, LOCAL_ID);
        assert_eq!(p.kind, PrincipalKind::Real);
        // 兼容投影：#658 起两类端点的无头回退统一 local
        assert_eq!(p.memory_scope(), "local");
        assert_eq!(p.acl_principal(), "local");
    }

    #[test]
    fn whitespace_header_counts_as_absent() {
        let p = resolve(&headers_with("   "), true);
        assert_eq!(p.kind, PrincipalKind::Real);
        assert_eq!(p.id, LOCAL_ID);
    }

    #[test]
    fn production_mode_never_uses_fixture_header() {
        for header in ["alice", "bob", "local", "  "] {
            let p = resolve(&headers_with(header), false);
            assert_eq!(p.kind, PrincipalKind::Real, "header={header:?}");
            assert_eq!(p.id, LOCAL_ID, "header={header:?}");
        }
    }
}
