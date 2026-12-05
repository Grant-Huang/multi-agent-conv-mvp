//! 展示决策：对话前台决定「文字还是图表」（#604 G1，第 4 线；设计 §3.2，会签结论见 #604）。
//!
//! 流程：规则先判（程序判定，判定权不在模型）→ 候选内模型结构化选择（json_schema，
//! `kind`/列引用都是枚举，**schema 无数值字段**——模型复述的数字无处可放，D-19）→
//! 解析后服务端校验（候选内类型 + 快照列集比对，V13）→
//! [`crate::view_card::build_view_card`] 校验并编译；任何拒绝都降级为文字回答。
//! 每次决策发事件 `conversation.view_decision`（DESIGN.md 10.3），卡片 `decision`
//! 字段随卡落库（V8/CH-G3）；决策事件只记 rule/candidates/chosen/结局，
//! 不带编译后的组件摘要（留痕链路：事件 → view_id → 卡片本体，见 #604 会签）。

use an_core::{SourceStrength, ViewCard, ViewColumn, ViewDataMode, ViewDataRef, ViewKind};
use an_llm::{ChatMessage, LlmClient};
use serde::Deserialize;
use serde_json::Value;

/// 工具 / 连接器结果交给展示决策的材料。
/// 列与行是服务端持有的快照（V11），不经模型；模型只产出类型与列引用。
#[derive(Debug, Clone)]
pub struct ViewMaterial {
    /// 同一卡片的所有版本共用（V6）
    pub view_id: String,
    pub revision: u32,
    pub title: String,
    /// 截至时间（V4，ISO 8601）
    pub as_of: String,
    /// 口径与单位（V4，白话）
    pub caliber: String,
    pub source_strength: SourceStrength,
    pub data_mode: ViewDataMode,
    /// 数据来自哪次查询 / 工具结果；None = 无来源，绝不生成图（V2/D-19）
    pub data_ref: Option<ViewDataRef>,
    pub columns: Vec<ViewColumn>,
    pub rows: Vec<serde_json::Map<String, Value>>,
}

/// 决策结局；卡片之外都回退为文字回答。
#[derive(Debug, Clone)]
pub enum ViewOutcome {
    /// 生成了图表卡（已编译 A2UI）；装箱避免枚举整体变大（ViewCard 含快照与编译产物）
    Card(Box<ViewCard>),
    /// 只回文字。`notice` = true 时回答需附「尚无系统数据核验」（V2：材料带数字但无来源）
    Text {
        rule: String,
        candidates: Vec<ViewKind>,
        notice: bool,
    },
    /// 模型选择未通过服务端校验 / 卡片构建被拒（如 V13 未知列），降级文字
    Rejected { reason: String },
}

/// 展示材料源接口：谁持有工具 / 连接器结果谁实现（连接器查询、MOM 指标接入时提供）。
/// 返回 `None` 表示本轮没有可展示的数据材料，前台行为与没有该接口时完全一致。
pub trait ViewSource: Send + Sync {
    fn view_material(
        &self,
        conversation_id: &str,
        user_text: &str,
    ) -> anyhow::Result<Option<ViewMaterial>>;
}

/// 出现过数字值的列 key（V3「少于 3 个数」与形状判定用）
fn numeric_keys(m: &ViewMaterial) -> Vec<String> {
    m.columns
        .iter()
        .filter(|c| {
            m.rows
                .iter()
                .any(|r| matches!(r.get(&c.key), Some(Value::Number(_))))
        })
        .map(|c| c.key.clone())
        .collect()
}

/// 粗判一个字符串值像不像时间（YYYY-MM… 开头即算，快照值来自服务端，误判只影响候选形状）
fn looks_like_time(v: &Value) -> bool {
    v.as_str()
        .and_then(|s| s.as_bytes().first())
        .is_some_and(|b| b.is_ascii_digit())
        && v.as_str()
            .is_some_and(|s| s.len() >= 8 && s.as_bytes()[4] == b'-')
}

/// 是不是时间列：列名 / 白话名带时间词，或多数行值形如日期
fn is_time_column(c: &ViewColumn, m: &ViewMaterial) -> bool {
    let words = ["时间", "日期", "date", "time", "day"];
    let named = words
        .iter()
        .any(|w| c.key.to_lowercase().contains(w) || c.label.to_lowercase().contains(w));
    named
        || m.rows
            .iter()
            .filter(|r| r.get(&c.key).is_some_and(looks_like_time))
            .count()
            >= 2
}

/// 是不是可作柱图分类轴的列：非数值、非时间
fn is_category_column(c: &ViewColumn, numeric: &[String], m: &ViewMaterial) -> bool {
    !numeric.contains(&c.key) && !is_time_column(c, m)
}

/// 规则层：按设计 §3.2 的数据形状表产出候选（程序判定，不进模型）。
/// 返回 (规则码, 候选)。`text` 始终在候选里（模型可以选择不画图）；
/// 柱 / 线只在数据足够（≥3 点）时出现；无来源时只给 `text`（V2/D-19）。
pub fn rule_candidates(m: &ViewMaterial) -> (String, Vec<ViewKind>) {
    // A. V2/D-19：没有数据来源就绝不画图（REQ-generative-ui-02）
    let Some(_) = m.data_ref else {
        return ("no_source".into(), vec![ViewKind::Text]);
    };
    // B. 没有数据行
    if m.rows.is_empty() {
        return ("no_rows".into(), vec![ViewKind::Text]);
    }
    let numeric = numeric_keys(m);
    // C. 全是文字列：多行可给明细表格，少行文字说得清（V3 的「文字说得清」）
    if numeric.is_empty() {
        return if m.rows.len() >= 3 {
            ("text_detail".into(), vec![ViewKind::Text, ViewKind::Table])
        } else {
            ("no_numeric".into(), vec![ViewKind::Text])
        };
    }
    match m.rows.len() {
        // D. 单个数值 → 指标卡（设计 §3.2 第一行）
        1 if numeric.len() == 1 => (
            "single_value".into(),
            vec![ViewKind::Text, ViewKind::Metric],
        ),
        1 => (
            "single_row".into(),
            vec![ViewKind::Text, ViewKind::Metric, ViewKind::Table],
        ),
        // E. V3：少于 3 个数不画图；两行表格也没有信息量 → 只回文字（REQ-generative-ui-13）
        2 => ("few_points".into(), vec![ViewKind::Text]),
        // F. ≥3 行：按形状给图表候选
        _ => {
            if m.columns.iter().any(|c| is_time_column(c, m)) {
                (
                    "time_series".into(),
                    vec![ViewKind::Text, ViewKind::Line, ViewKind::Table],
                )
            } else if m.columns.iter().any(|c| is_category_column(c, &numeric, m)) {
                if m.columns.len() >= 3 {
                    (
                        "categorical".into(),
                        vec![ViewKind::Text, ViewKind::Bar, ViewKind::Table],
                    )
                } else {
                    ("categorical".into(), vec![ViewKind::Text, ViewKind::Bar])
                }
            } else {
                ("detail".into(), vec![ViewKind::Text, ViewKind::Table])
            }
        }
    }
}

/// 模型选择的扁平输出。只含类型、列引用与说明，没有任何数值字段（D-19）。
#[derive(Debug, Deserialize)]
pub struct ViewChoice {
    pub kind: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub values: Vec<String>,
    #[serde(default)]
    pub reason: String,
}

/// 类型字符串 → 枚举（V1 白名单，精确匹配）
pub(crate) fn parse_kind(s: &str) -> Option<ViewKind> {
    match s {
        "metric" => Some(ViewKind::Metric),
        "bar" => Some(ViewKind::Bar),
        "line" => Some(ViewKind::Line),
        "table" => Some(ViewKind::Table),
        "text" => Some(ViewKind::Text),
        _ => None,
    }
}

/// 枚举 → 类型字符串（schema 枚举与事件留痕用）
pub(crate) fn kind_str(k: ViewKind) -> &'static str {
    match k {
        ViewKind::Metric => "metric",
        ViewKind::Bar => "bar",
        ViewKind::Line => "line",
        ViewKind::Table => "table",
        ViewKind::Text => "text",
    }
}

/// 候选列表 → 类型字符串（事件留痕用）
fn kinds_str(candidates: &[ViewKind]) -> Vec<&'static str> {
    candidates.iter().map(|k| kind_str(*k)).collect()
}

/// 候选内选择的结构化输出 schema：kind / category / values 全部枚举限定。
/// 刻意没有数值字段：数字由服务端从快照里取（D-19），模型输出里没有放数字的地方。
pub(crate) fn choice_schema(candidates: &[ViewKind], columns: &[ViewColumn]) -> Value {
    use serde_json::json;
    let kinds: Vec<&str> = candidates.iter().map(|k| kind_str(*k)).collect();
    let mut keys: Vec<&str> = columns.iter().map(|c| c.key.as_str()).collect();
    keys.push(""); // category 不适用（指标 / 表格）时填空串
    json!({
        "type": "object",
        "properties": {
            "kind": { "type": "string", "enum": kinds },
            "title": { "type": "string", "maxLength": 40 },
            "category": { "type": "string", "enum": keys },
            "values": { "type": "array", "items": { "type": "string",
                "enum": columns.iter().map(|c| c.key.as_str()).collect::<Vec<_>>() } },
            "reason": { "type": "string", "maxLength": 60 }
        },
        "required": ["kind", "title", "values", "reason"]
    })
}

/// 给选择模型看的数据形状（只有形状不给数值，D-19：没有数字可复述）
fn shape_digest(m: &ViewMaterial, time_key: Option<&str>) -> String {
    let cols = m
        .columns
        .iter()
        .map(|c| match c.unit.as_deref() {
            Some(u) if !u.is_empty() => format!("{}（{}，单位 {u}）", c.key, c.label),
            _ => format!("{}（{}）", c.key, c.label),
        })
        .collect::<Vec<_>>()
        .join("、");
    format!(
        "- 列：{cols}\n- 行数：{}\n- 时间列：{}",
        m.rows.len(),
        time_key.unwrap_or("无")
    )
}

/// 展示决策入口：规则先判 → 候选内模型选择 → 解析后校验 → `build_view_card`；
/// 任何拒绝都降级文字。`conv_id` / `task_id` 只用于事件留痕（CH-G3，关联会话 ID 或任务 ID）。
pub async fn decide_view(
    m: &ViewMaterial,
    llm: &LlmClient,
    conv_id: &str,
    task_id: Option<&str>,
) -> ViewOutcome {
    let (rule, candidates) = rule_candidates(m);
    // 规则已判定只回文字：不调用模型（判定权在程序；REQ-generative-ui-02/13）
    if candidates == [ViewKind::Text] {
        let notice = m.data_ref.is_none();
        tracing::info!(
            event = "conversation.view_decision",
            conv_id = %conv_id,
            task_id = ?task_id,
            rule = %rule,
            candidates = ?kinds_str(&candidates),
            chosen = "text",
            outcome = "text",
            "展示决策：只回文字（规则判定，未调用模型）"
        );
        return ViewOutcome::Text {
            rule,
            candidates,
            notice,
        };
    }

    // 候选内模型选择（json_schema：kind/列引用都是枚举，无数值字段）
    let time_key = m.columns.iter().find(|c| is_time_column(c, m));
    let system = crate::prompts::view_choice_system_prompt(&shape_digest(
        m,
        time_key.map(|c| c.key.as_str()),
    ));
    let messages = [
        ChatMessage::system(system),
        ChatMessage::user("为这份工具结果选一个展示方式，并指定引用哪些列。".to_string()),
    ];
    let schema = choice_schema(&candidates, &m.columns);
    // 业务校验放在解析之后（见下）：格式不合格由 chat_json 反馈重试，业务拒绝不重试
    let started = std::time::Instant::now();
    let parsed = llm
        .chat_json::<ViewChoice, _>(&messages, "view_choice", &schema, |_| Ok(()))
        .await;
    let (choice, attempts) = match parsed {
        Ok(s) => (s.value, s.attempts),
        Err(e) => {
            tracing::warn!(
                event = "conversation.view_decision",
                conv_id = %conv_id,
                task_id = ?task_id,
                rule = %rule,
                outcome = "model_failed",
                code = %e.code,
                attempts = e.attempts,
                "展示决策：模型选择失败，回退文字"
            );
            return ViewOutcome::Text {
                rule: format!("{rule}+model_failed"),
                candidates,
                notice: false,
            };
        }
    };
    let elapsed_ms = started.elapsed().as_millis() as u64;

    // 解析后校验（对话前台侧执行位；schema 枚举之外的第二道，V13）：
    // 类型必须在候选内，列引用必须出现在快照列集里；不通过就拒绝生成、降级文字，不重试
    let keys: Vec<&str> = m.columns.iter().map(|c| c.key.as_str()).collect();
    let known = |k: &str| keys.contains(&k);
    let chosen = parse_kind(&choice.kind);
    let Some(chosen) = chosen.filter(|k| candidates.contains(k)) else {
        tracing::warn!(
            event = "conversation.view_decision",
            conv_id = %conv_id,
            task_id = ?task_id,
            rule = %rule,
            outcome = "rejected",
            chosen = %choice.kind,
            "展示决策：类型不在候选内，降级文字"
        );
        return ViewOutcome::Rejected {
            reason: format!("选择的展示类型「{}」不在候选里", choice.kind),
        };
    };
    if let Some(bad) = choice
        .values
        .iter()
        .chain(std::iter::once(&choice.category))
        .find(|k| !k.is_empty() && !known(k))
    {
        tracing::warn!(
            event = "conversation.view_decision",
            conv_id = %conv_id,
            task_id = ?task_id,
            rule = %rule,
            outcome = "rejected",
            column = %bad,
            "展示决策：引用了快照里没有的列（V13），降级文字"
        );
        return ViewOutcome::Rejected {
            reason: format!("引用了快照里没有的列“{bad}”"),
        };
    }
    if matches!(chosen, ViewKind::Bar | ViewKind::Line | ViewKind::Metric)
        && choice.values.is_empty()
    {
        tracing::warn!(
            event = "conversation.view_decision",
            conv_id = %conv_id,
            task_id = ?task_id,
            rule = %rule,
            outcome = "rejected",
            chosen = kind_str(chosen),
            "展示决策：图表未指定取值列，降级文字"
        );
        return ViewOutcome::Rejected {
            reason: "没有指定要展示的数值列".into(),
        };
    }

    // 模型选了 text：文字说得清（V3 的另一半，判定权在模型，但只有程序给的候选里才可能有图）
    if chosen == ViewKind::Text {
        tracing::info!(
            event = "conversation.view_decision",
            conv_id = %conv_id,
            task_id = ?task_id,
            rule = %rule,
            candidates = ?kinds_str(&candidates),
            chosen = "text",
            outcome = "text",
            reason = %choice.reason,
            attempts,
            elapsed_ms,
            "展示决策：模型选择用文字说明"
        );
        return ViewOutcome::Text {
            rule,
            candidates,
            notice: false,
        };
    }

    // 构建卡片：快照与留痕由服务端填，模型输出只有类型 / 列引用 / 标题
    let input = crate::view_card::ViewInput {
        view_id: m.view_id.clone(),
        revision: m.revision,
        kind: choice.kind.clone(),
        title: match choice.title.trim() {
            "" => m.title.clone(),
            t => t.to_string(),
        },
        as_of: m.as_of.clone(),
        caliber: m.caliber.clone(),
        source_strength: m.source_strength,
        data_mode: m.data_mode,
        data_ref: m.data_ref.clone(),
        columns: m.columns.clone(),
        rows: m.rows.clone(),
        category: match choice.category.is_empty() {
            true => None,
            false => Some(choice.category.clone()),
        },
        values: choice.values.clone(),
        decision: an_core::ViewDecision {
            rule,
            candidates,
            chosen,
        },
    };
    match crate::view_card::build_view_card(input) {
        Ok(card) => {
            tracing::info!(
                event = "conversation.view_decision",
                conv_id = %conv_id,
                task_id = ?task_id,
                rule = %card.decision.rule,
                candidates = ?kinds_str(&card.decision.candidates),
                chosen = kind_str(card.decision.chosen),
                outcome = "card",
                view_id = %card.view_id,
                attempts,
                elapsed_ms,
                "展示决策：生成图表卡"
            );
            ViewOutcome::Card(Box::new(card))
        }
        Err(rej) => {
            tracing::warn!(
                event = "conversation.view_decision",
                conv_id = %conv_id,
                task_id = ?task_id,
                rule = %choice.kind,
                outcome = "rejected",
                reason = %rej.message(),
                attempts,
                elapsed_ms,
                "展示决策：卡片构建被拒绝，降级文字"
            );
            ViewOutcome::Rejected {
                reason: rej.message(),
            }
        }
    }
}

/// 规则层的形状表单测（业务用例在 tests/view_decision.rs）
#[cfg(test)]
mod tests {
    use super::*;
    use an_core::{ViewColumn, ViewDataRef};

    fn col(key: &str, label: &str) -> ViewColumn {
        ViewColumn {
            key: key.into(),
            label: label.into(),
            unit: None,
        }
    }

    fn material(columns: Vec<ViewColumn>, rows: usize, sourced: bool) -> ViewMaterial {
        ViewMaterial {
            view_id: "v".into(),
            revision: 1,
            title: "t".into(),
            as_of: "2026-12-04T00:00:00-08:00".into(),
            caliber: "口径".into(),
            source_strength: SourceStrength::SystemExact,
            data_mode: ViewDataMode::Simulated,
            data_ref: sourced.then(|| ViewDataRef {
                source_id: "s@1".into(),
                query_id: "q".into(),
            }),
            columns,
            rows: vec![serde_json::Map::new(); rows],
        }
    }

    /// V2/D-19：无来源只给 text；无行同样只给 text
    #[test]
    fn no_source_and_no_rows_yield_text_only() {
        let cols = vec![col("a", "甲"), col("b", "乙")];
        let (rule, c) = rule_candidates(&material(cols.clone(), 5, false));
        assert_eq!(rule, "no_source");
        assert_eq!(c, vec![ViewKind::Text]);
        let (rule, c) = rule_candidates(&material(cols, 0, true));
        assert_eq!(rule, "no_rows");
        assert_eq!(c, vec![ViewKind::Text]);
    }

    /// V3：少于 3 行（且非单值）不出现柱 / 线候选；单值给指标卡
    #[test]
    fn few_points_exclude_charts_single_value_gives_metric() {
        let cols = vec![col("day", "日期"), col("oee", "OEE")];
        let mut m = material(cols.clone(), 2, true);
        for (i, r) in m.rows.iter_mut().enumerate() {
            r.insert("day".into(), serde_json::json!(format!("2026-12-0{i}")));
            r.insert("oee".into(), serde_json::json!(80 + i));
        }
        let (rule, c) = rule_candidates(&m);
        assert_eq!(rule, "few_points");
        assert_eq!(c, vec![ViewKind::Text]);

        m.rows.truncate(1);
        let (rule, c) = rule_candidates(&m);
        assert_eq!(rule, "single_value");
        assert_eq!(c, vec![ViewKind::Text, ViewKind::Metric]);
    }

    /// 形状表：时间序列给线图候选，分类给柱图，多列加表格
    #[test]
    fn shapes_map_to_chart_candidates() {
        let mut m = material(vec![col("day", "日期"), col("oee", "OEE")], 5, true);
        for (i, r) in m.rows.iter_mut().enumerate() {
            r.insert("day".into(), serde_json::json!(format!("2026-12-0{i}")));
            r.insert("oee".into(), serde_json::json!(80 + i));
        }
        let (rule, c) = rule_candidates(&m);
        assert_eq!(rule, "time_series");
        assert!(c.contains(&ViewKind::Line));
        assert!(!c.contains(&ViewKind::Bar), "时间序列不给柱图候选");

        // 同列名换成非时间名：无时间列、有分类列 → 柱图
        let mut m2 = m.clone();
        m2.columns[0] = col("line", "产线");
        for (i, r) in m2.rows.iter_mut().enumerate() {
            r.insert("line".into(), serde_json::json!(format!("L{i}")));
        }
        let (rule, c) = rule_candidates(&m2);
        assert_eq!(rule, "categorical");
        assert!(c.contains(&ViewKind::Bar));
        assert!(!c.contains(&ViewKind::Line), "分类数据不给线图候选");
    }

    /// 选择 schema 没有任何数值字段，kind 枚举等于候选（D-19；RT-VIEWDEC-01 的快速版）
    #[test]
    fn choice_schema_has_no_numeric_fields_and_limited_kind_enum() {
        let cols = vec![
            col("day", "日期"),
            ViewColumn {
                key: "oee".into(),
                label: "OEE".into(),
                unit: Some("%".into()),
            },
        ];
        let candidates = vec![ViewKind::Text, ViewKind::Line, ViewKind::Table];
        let s = choice_schema(&candidates, &cols);
        let kinds: Vec<&str> = s["properties"]["kind"]["enum"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap())
            .collect();
        assert_eq!(kinds, vec!["text", "line", "table"]);
        for (_k, v) in s["properties"].as_object().unwrap() {
            let t = v.get("type").and_then(|t| t.as_str());
            assert!(t != Some("number") && t != Some("integer"));
        }
    }

    /// 时间列识别：列名带时间词，或值形如日期
    #[test]
    fn time_column_detection() {
        let cols = vec![col("d", "记录时间"), col("oee", "OEE")];
        let mut m = material(cols, 3, true);
        for (i, r) in m.rows.iter_mut().enumerate() {
            r.insert(
                "d".into(),
                serde_json::json!(format!("2026-12-0{i}T08:00:00")),
            );
            r.insert("oee".into(), serde_json::json!(80 + i));
        }
        assert!(is_time_column(&m.columns[0], &m));
        assert!(!is_time_column(&m.columns[1], &m));

        // 列名不含时间词，但值形如日期也算（列与行数据同步换成新键）
        m.columns[0] = col("k", "键");
        for (i, r) in m.rows.iter_mut().enumerate() {
            r.remove("d");
            r.insert(
                "k".into(),
                serde_json::json!(format!("2026-12-0{i}T08:00:00")),
            );
        }
        assert!(is_time_column(&m.columns[0], &m));
        // 数值列不是时间列
        assert!(!is_time_column(&m.columns[1], &m));
    }
}
