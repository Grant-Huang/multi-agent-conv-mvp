//! 私聊投递出口（#577 第三部分；设计见 docs/ai-desktop/DESIGN.md 第 7.1、7.2 节）。
//!
//! “私聊”就是助理消息流（首页「为你关注」栏）。统一提醒管道把候选送到这里落库；
//! 候选的产生、去重、频控与静默时段属于管道的其余步骤，不在本模块。

use anyhow::Result;

use crate::store::Store;

/// 一条待投递的提醒候选（7.1 通知字段）。
#[derive(Debug, Clone)]
pub struct Candidate {
    /// 候选唯一 id（幂等键；内省候选用 finding_id 派生）
    pub id: String,
    /// 原因：为什么推给用户（落为消息正文）
    pub reason: String,
    /// 标题（一句话）
    pub title: String,
    /// 产生方 agent id（落为 `agent:<id>` 署名）
    pub agent_id: String,
    /// 关联 Task（可空）
    pub task_id: Option<String>,
    /// 优先级 0..=3（P0 最高）
    pub priority: u8,
    /// 内省候选标「待核实」
    pub unverified: bool,
}

/// 投递一条候选到私聊：返回 true 表示新写入，false 表示该 id 已投递过（幂等）。
/// 只写助理消息表，不碰任何会话，所以不会打断用户当前会话。
pub fn deliver(store: &Store, c: &Candidate) -> Result<bool> {
    // P0/P1 记为 urgent，其余 ordinary（与 7.1 候选来源表的 urgent/ordinary 口径一致）
    let kind = if c.priority <= 1 {
        "urgent"
    } else {
        "ordinary"
    };
    // 不新增接口字段：「待核实」写进标题前缀，前端原样显示
    let title = if c.unverified {
        format!("【待核实】{}", c.title)
    } else {
        c.title.clone()
    };
    store.insert_desktop_assistant_message(
        &c.id,
        kind,
        &title,
        &c.reason,
        &format!("agent:{}", c.agent_id),
        c.task_id.as_deref(),
    )
}
