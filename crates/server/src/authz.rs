//! 通用授权入口（#397 P2/S2a）——契约 identity-and-approval A7 的策略闸门。
//!
//! `authorize(principal, action, resource, store)` 是所有受控资源访问的统一判定点：
//! 1. **范围闸门**：动作所需 Scope（read / approve / manage）必须在 `principal.scopes` 内
//!    （S2a 起契约化；夹具与本机默认身份默认全量，行为兼容；真实差异随 S4 登录与组织模型）；
//! 2. **资源闸门**：逐资源校验归属/授权——证据走既有授权表（`desktop_evidence_grants`，
//!    含撤权），S2b 增任务/会话（归属随会话派生，2026-12-03 用户批准）。
//!
//! 未授权判定一律 `Deny`（查询错误也按拒绝处理，不放行 / fail-closed）。

use crate::identity::{Principal, Scope};
use an_runtime::store::Store;

/// 受控资源。S2a 证据；S2b 增任务（归属随会话派生，2026-12-04 批准）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resource {
    Evidence(String),
    Task(String),
}

/// 判定结果。Deny 不区分原因（不向调用方泄漏判定细节）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Allow,
    Deny,
}

/// 授权数据源（隔离 store 细节，测试可注入桩）。
pub trait AuthorizeStore {
    /// 证据授权表：该 principal 对该证据是否有未撤回的授权。
    fn evidence_grant_active(&self, evidence_id: &str, principal_id: &str) -> anyhow::Result<bool>;
    /// 任务归属（随会话派生；孤儿 → local）。None = 任务不存在。
    fn task_owner(&self, id: &str) -> anyhow::Result<Option<String>>;
}

impl AuthorizeStore for Store {
    fn evidence_grant_active(&self, evidence_id: &str, principal_id: &str) -> anyhow::Result<bool> {
        self.has_active_evidence_grant(evidence_id, principal_id)
    }

    fn task_owner(&self, id: &str) -> anyhow::Result<Option<String>> {
        Store::task_owner(self, id).map_err(|e| anyhow::anyhow!("{e:#}"))
    }
}

/// 统一判定入口：范围闸门 → 资源闸门，任一不过即 Deny。
pub fn authorize(
    principal: &Principal,
    action: Scope,
    resource: &Resource,
    store: &dyn AuthorizeStore,
) -> Decision {
    if !principal.has_scope(action) {
        return Decision::Deny;
    }
    match resource {
        Resource::Evidence(id) => {
            match store.evidence_grant_active(id, &principal.id) {
                Ok(true) => Decision::Allow,
                // 无授权 / 查询失败：一律拒绝
                Ok(false) | Err(_) => Decision::Deny,
            }
        }
        Resource::Task(id) => match store.task_owner(id) {
            // 归属即授权：任务随会话派生（孤儿已在 store 侧折算为 local）
            Ok(Some(owner)) if owner == principal.id => Decision::Allow,
            // 不存在 / 非本人 / 查询失败：一律拒绝
            _ => Decision::Deny,
        },
    }
}
