//! RT-IDEN-03：authorize 统一授权入口判定矩阵（#397 P2/S2a，跨 crate 契约）。
//! 用例定义见 docs/testing/cases/RT-IDEN-03.yaml。Red→Green 实录见
//! docs/testing/evidence/identity-s2a-2026-12-04.md（Red=资源闸门恒 Deny 桩）。

use an_server::authz::{authorize, AuthorizeStore, Decision, Resource};
use an_server::identity::{self, Principal, Scope, FIXTURE_HEADER};
use axum::http::HeaderMap;
use std::cell::Cell;

struct StubGrants {
    active: Vec<(String, String)>,
    fail: Cell<bool>,
}
impl StubGrants {
    fn with(grants: &[(&str, &str)]) -> Self {
        StubGrants {
            active: grants
                .iter()
                .map(|(e, p)| (e.to_string(), p.to_string()))
                .collect(),
            fail: Cell::new(false),
        }
    }
}
impl AuthorizeStore for StubGrants {
    fn evidence_grant_active(&self, evidence_id: &str, principal_id: &str) -> anyhow::Result<bool> {
        if self.fail.get() {
            anyhow::bail!("注入的查询失败");
        }
        Ok(self
            .active
            .iter()
            .any(|(e, p)| e == evidence_id && p == principal_id))
    }

    fn task_owner(&self, _id: &str) -> anyhow::Result<Option<String>> {
        // RT-IDEN-03 只覆盖证据资源闸门；任务归属闸门由 RT-IDEN-10~14 另测
        Ok(None)
    }
}

fn fixture_principal(id: &str) -> Principal {
    let mut h = HeaderMap::new();
    h.insert(FIXTURE_HEADER, id.parse().unwrap());
    identity::resolve(&h, true)
}

fn local_principal() -> Principal {
    identity::resolve(&HeaderMap::new(), true)
}

/// RT-IDEN-03（范围闸门）：缺 approve scope 的身份，对需授权动作一律 Deny（有资源授权也不行）。
#[test]
fn rt_iden_03_scope_gate_denies_missing_scope() {
    let store = StubGrants::with(&[("ev-1", "alice")]);
    let mut alice = fixture_principal("alice");
    alice.scopes.retain(|s| *s != Scope::Approve);
    let d = authorize(
        &alice,
        Scope::Approve,
        &Resource::Evidence("ev-1".into()),
        &store,
    );
    assert_eq!(d, Decision::Deny, "缺 approve scope 应拒绝");
    // 其余 scope 不受影响
    let d2 = authorize(
        &alice,
        Scope::Read,
        &Resource::Evidence("ev-1".into()),
        &store,
    );
    assert_eq!(d2, Decision::Allow);
}

/// RT-IDEN-03（资源闸门）：有 scope 但无资源授权（含查询失败）一律 Deny，有授权 Allow。
#[test]
fn rt_iden_03_resource_gate_grant_and_fail_closed() {
    let store = StubGrants::with(&[("ev-1", "alice")]);
    let alice = fixture_principal("alice");
    assert_eq!(
        authorize(
            &alice,
            Scope::Read,
            &Resource::Evidence("ev-1".into()),
            &store
        ),
        Decision::Allow,
        "有授权应放行"
    );
    assert_eq!(
        authorize(
            &alice,
            Scope::Read,
            &Resource::Evidence("ev-2".into()),
            &store
        ),
        Decision::Deny,
        "无授权应拒绝"
    );
    store.fail.set(true);
    assert_eq!(
        authorize(
            &alice,
            Scope::Read,
            &Resource::Evidence("ev-1".into()),
            &store
        ),
        Decision::Deny,
        "授权查询失败应按拒绝处理（fail-closed）"
    );
}

/// RT-IDEN-03（默认契约）：夹具与本机默认身份默认全量 scope（S2a 行为兼容），org_scope 恒 None。
#[test]
fn rt_iden_03_default_principals_hold_all_scopes() {
    for p in [fixture_principal("bob"), local_principal()] {
        for s in [Scope::Read, Scope::Approve, Scope::Manage] {
            assert!(p.has_scope(s), "{p:?} 应默认持有 {s:?}");
        }
        assert_eq!(p.org_scope, None, "org_scope 为预留字段，S2a 恒 None");
    }
}
