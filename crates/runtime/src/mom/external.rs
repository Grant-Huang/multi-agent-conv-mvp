//! World Adapter S1-a/P3（#684）：外部世界（MOM-MCP Mock MES）业务写的动作登记与回执落账。
//!
//! 与 `des::remote`（本仓 DES 基线，D-53 冻结）平行：案例经案例卡批准（`production` scope，
//! 复用既有批准语义）后，**可信服务**（服务层 World Adapter Execute）经受信通道调用外部
//! 世界写工具。引擎职责只有三步，全部走既有 `update` 持久提交边界：
//! 1. 校验批准仍有效（不改状态；`external_write_approved`）；
//! 2. 幂等登记动作（`external_begin_write`，动作键与 DES 同构 `案例:方案修订:production:工具`；
//!    登记发生在对来源发送之前，进程在发送与回执之间中断时动作保持已受理，可对账）；
//! 3. 回执写回动作（`external_record_receipt`，`ok=true` → 保持已受理并记回执；`ok=false`
//!    → FAILED + PARTIAL + 补偿事件；传输不确定 → UNKNOWN，保持 VERIFYING）。
//!
//! 不做夹具语义：不计工具预算、不占夹具资源预约（那是进程内夹具世界的业务）。
//! 外部通道的幂等与批准关联由服务层与 MOM-MCP 共同保证：宿主以
//! `wa-mcpmes:{案例}:{方案修订}:production` 作 `authorization_ref`（不透明关联串），
//! MOM-MCP 按 run+幂等键拒绝换关联的重放（`IDEMPOTENCY_CONFLICT`）。

use crate::mom::engine::{emit, ensure_active};
use crate::mom::model::fixture_policy;
use crate::mom::Engine;
use anyhow::{ensure, Context, Result};
use serde_json::{json, Value};

/// 外部世界写唯一开放的批准作用域（复用案例卡 `production` 批准语义）。
pub const EXTERNAL_SCOPE: &str = "production";

impl Engine {
    /// 校验（只读）外部世界写所需的批准仍有效：案例活跃、批准存在、方案修订与资源版本
    /// 一致、批准未过期、证据快照未过期。与 `dispatch_approved` 的批准校验同口径。
    pub fn external_write_approved(&self, id: &str, revision: u64, scope: &str) -> Result<()> {
        let s = &self.state;
        let c = s.cases.get(id).context("unknown case")?;
        ensure_active(c)?;
        ensure!(c.stage != "BLOCKED", "case blocked");
        let a = c.approvals.get(scope).context("approval required")?;
        ensure!(
            a.plan_revision == revision && revision == c.plan_revision,
            "approval stale or expired"
        );
        ensure!(s.now <= a.expires_at, "approval stale or expired");
        ensure!(
            a.resource_version == c.resource_version,
            "approval stale or expired"
        );
        ensure!(
            s.now <= c.resource_observed_at + fixture_policy(&c.scenario).snapshot_ttl_minutes,
            "evidence snapshot stale; refresh plan"
        );
        Ok(())
    }

    /// 幂等登记一次外部世界写动作（发送给来源之前调用）。同组同工具已有动作时按幂等
    /// 语义返回原动作键（已有动作必须处于可对账状态）；同组不同工具视为批准下的另一
    /// 子动作，允许分别执行。
    pub fn external_begin_write(
        &mut self,
        id: &str,
        revision: u64,
        scope: &str,
        tool: &str,
    ) -> Result<String> {
        self.external_write_approved(id, revision, scope)?;
        self.update(|s, events| {
            let c = s.cases.get_mut(id).context("unknown case")?;
            let group = format!("{id}:{revision}:{scope}");
            let key = format!("{group}:{tool}");
            if let Some(existing) = c.actions.get(&key) {
                ensure!(
                    matches!(existing.state.as_str(), "ACCEPTED" | "UNKNOWN" | "VERIFIED"),
                    "existing dispatch failed; receipt reconciliation required"
                );
                return Ok(key);
            }
            c.actions.insert(
                key.clone(),
                crate::mom::model::Action {
                    key: key.clone(),
                    tool: tool.into(),
                    state: "ACCEPTED".into(),
                    accepted_at: s.now,
                    complete_at: s.now,
                    receipt: key.clone(),
                    verification: None,
                },
            );
            c.stage = "VERIFYING".into();
            c.execution_block = None;
            emit(
                c,
                s.now,
                "ActionAccepted",
                json!({"scope":scope,"tool":tool,"provenance":"mcpmes"}),
                events,
            );
            Ok(key)
        })
    }

    /// 把外部世界的写回执写回动作账本。回执形状（服务层归一后）：
    /// `{"ok":true,…}` 成功受理；`{"ok":false,"code":…}` 来源确定拒绝（无业务副作用）；
    /// `{"unknown":true,"reason":…}` 传输不确定（可能已送达，待对账）。
    pub fn external_record_receipt(
        &mut self,
        id: &str,
        revision: u64,
        scope: &str,
        tool: &str,
        receipt: &Value,
    ) -> Result<()> {
        let key = format!("{id}:{revision}:{scope}:{tool}");
        self.update(|s, events| {
            let now = s.now;
            let c = s.cases.get_mut(id).context("unknown case")?;
            let a = c.actions.get_mut(&key).context("unknown action")?;
            if receipt["unknown"] == true {
                a.state = "UNKNOWN".into();
                a.receipt = format!(
                    "mcpmes-unknown:{}",
                    receipt["reason"].as_str().unwrap_or("transport uncertain")
                );
                return Ok(());
            }
            if receipt["ok"] == true {
                a.state = "ACCEPTED".into();
                let reference = receipt["authorization_ref"]
                    .as_str()
                    .or(receipt["work_order"].as_str())
                    .unwrap_or(&key);
                a.receipt = format!("mcpmes-op:{reference}");
                return Ok(());
            }
            // 来源确定拒绝：无业务副作用，动作记为失败并请求补偿审视。
            let reason = receipt["code"]
                .as_str()
                .or(receipt["error"].as_str())
                .unwrap_or("write rejected by source");
            a.state = "FAILED".into();
            a.receipt = format!("mcpmes-rejected:{reason}");
            a.complete_at = now;
            c.stage = "PARTIAL".into();
            emit(
                c,
                now,
                "CompensationRequired",
                json!({
                    "released":"none",
                    "reason":reason,
                    "irreversible":"none; source confirmed no business side effect",
                    "provenance":"mcpmes"
                }),
                events,
            );
            Ok(())
        })
    }
}

/// 外部世界的 `authorization_ref` 关联串（批准 id+案例+方案修订；不透明、≤256 字节、
/// 无控制字符，MOM-MCP 原样回显并按 run+幂等键校验重放）。
pub fn authorization_ref(case_id: &str, revision: u64, scope: &str) -> String {
    format!("wa-mcpmes:{case_id}:{revision}:{scope}")
}
