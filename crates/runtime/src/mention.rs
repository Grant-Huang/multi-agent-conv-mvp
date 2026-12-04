//! 会话内 @ 指名专业 Agent（#590 M1）——解析与类型化错误。
//!
//! 口径（方案 docs/agent-mention-routing.md，2026-12-04 用户批准）：
//! - 只有消息**开头**的 `@<token>` 是指名（token 到空白符为止）——避免把邮箱、
//!   订单号等正文里的 @ 误当指名；UI 选择器直接插入 agent_id（接口约定）；
//! - 匹配顺序：agent_id 精确 → name 唯一精确；命中多张 → 歧义失败；
//! - 无 @ 开头 = 非指名回合，走正常判断；
//! - @ 开头但名字不存在 / 歧义 → 指名失败：回合报错并给候选列表，
//!   绝不静默回退（宪章 CH-P3）。

use an_core::AgentCard;

/// 指名解析结果。
#[derive(Debug, Clone)]
pub enum MentionParse {
    /// 消息不以 @ 开头：非指名回合
    None,
    /// 指名命中
    Mention(Mention),
    /// 指名失败（不静默回退）
    Failed(MentionError),
}

/// 命中的指名。
#[derive(Debug, Clone)]
pub struct Mention {
    pub agent_id: String,
    pub display_name: String,
    /// 剥离 @ 记号后的问题文本（发给执行者；用户原文仍留轨迹与消息记录）
    pub remaining_text: String,
}

/// 指名失败。
#[derive(Debug, Clone)]
pub enum MentionError {
    /// 名字不存在
    NotFound {
        token: String,
        candidates: Vec<String>,
    },
    /// 名字命中多张卡片
    Ambiguous {
        token: String,
        candidates: Vec<String>,
    },
}

impl MentionError {
    /// 候选列表（"id（显示名）"，按 id 排序；给 400 响应与用户提示用）。
    pub fn candidate_list(cards: &[AgentCard]) -> Vec<String> {
        let mut v: Vec<String> = cards
            .iter()
            .filter(|c| c.enabled)
            .map(|c| format!("{}（{}）", c.id, c.name))
            .collect();
        v.sort();
        v
    }

    pub fn message(&self) -> String {
        match self {
            MentionError::NotFound { token, candidates } => format!(
                "没有找到名为「{token}」的专业 Agent。可指名：{}",
                candidates.join("、")
            ),
            MentionError::Ambiguous { token, candidates } => format!(
                "「{token}」匹配到多个专业 Agent（{}），请用完整 id 指名。",
                candidates.join("、")
            ),
        }
    }

    pub fn candidates(&self) -> &[String] {
        match self {
            MentionError::NotFound { candidates, .. }
            | MentionError::Ambiguous { candidates, .. } => candidates,
        }
    }
}

impl std::fmt::Display for MentionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message())
    }
}

impl std::error::Error for MentionError {}

/// 解析消息开头的 @ 指名。
pub fn parse(text: &str, cards: &[AgentCard]) -> MentionParse {
    let trimmed = text.trim_start();
    let Some(rest) = trimmed.strip_prefix('@') else {
        return MentionParse::None;
    };
    let token: String = rest.chars().take_while(|c| !c.is_whitespace()).collect();
    if token.is_empty() {
        // "@ 后面没有名字"：不当作指名（可能是正文里的其他用法），交正常判断
        return MentionParse::None;
    }
    let skip = 1 + token.len(); // '@' + token；token 截断在空白处，字节边界安全
    let remaining_text = trimmed[skip..].trim_start().to_string();

    // agent_id 精确优先
    if let Some(card) = cards.iter().find(|c| c.id == token) {
        return MentionParse::Mention(Mention {
            agent_id: card.id.clone(),
            display_name: card.name.clone(),
            remaining_text,
        });
    }
    // name 唯一精确
    let by_name: Vec<&AgentCard> = cards.iter().filter(|c| c.name == token).collect();
    match by_name.as_slice() {
        [card] => MentionParse::Mention(Mention {
            agent_id: card.id.clone(),
            display_name: card.name.clone(),
            remaining_text,
        }),
        [] => MentionParse::Failed(MentionError::NotFound {
            token,
            candidates: MentionError::candidate_list(cards),
        }),
        _ => MentionParse::Failed(MentionError::Ambiguous {
            token,
            candidates: MentionError::candidate_list(cards),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(id: &str, name: &str) -> AgentCard {
        AgentCard {
            id: id.into(),
            kind: "builtin".into(),
            agent_type: id.into(),
            location: "本机".into(),
            max_concurrent: 1,
            role: an_core::Role::General,
            name: name.into(),
            description: String::new(),
            tools: vec![],
            enabled: true,
            disabled_reason: None,
        }
    }

    #[test]
    fn no_leading_at_is_normal_turn() {
        let cards = [card("general", "通用助理")];
        assert!(matches!(
            parse("看看 data/x.csv", &cards),
            MentionParse::None
        ));
        // 正文里的 @ 不是指名
        assert!(matches!(
            parse("联系 foo@bar.com 确认", &cards),
            MentionParse::None
        ));
    }

    #[test]
    fn id_exact_and_name_unique_hit() {
        let cards = [card("general", "通用助理"), card("hermes@a", "赫尔墨斯")];
        let m = match parse("@general 帮我看看", &cards) {
            MentionParse::Mention(m) => m,
            other => panic!("{other:?}"),
        };
        assert_eq!(m.agent_id, "general");
        assert_eq!(m.remaining_text, "帮我看看");
        // 显示名唯一命中
        let m2 = match parse("@赫尔墨斯 你好", &cards) {
            MentionParse::Mention(m) => m,
            other => panic!("{other:?}"),
        };
        assert_eq!(m2.agent_id, "hermes@a");
    }

    #[test]
    fn unknown_and_ambiguous_fail_with_candidates() {
        let cards = [card("general", "助理"), card("codex", "助理")];
        match parse("@不存在的 这是什么", &cards) {
            MentionParse::Failed(e) => {
                assert!(matches!(e, MentionError::NotFound { .. }));
                assert_eq!(e.candidates().len(), 2);
            }
            other => panic!("{other:?}"),
        }
        // 同显示名两张卡 → 歧义
        match parse("@助理 你好", &cards) {
            MentionParse::Failed(e) => assert!(matches!(e, MentionError::Ambiguous { .. })),
            other => panic!("{other:?}"),
        }
    }
}
