//! 图表卡生成：校验 + 编译到 A2UI（#603 G1 PR ②；契约 docs/contracts/view-spec.md，
//! 决定 docs/decisions/2026-12-04-view-card-g1-design.md）。
//!
//! 唯一入口 [`build_view_card`]：展示决策代码（第 4 线）把“选好的类型 + 工具结果快照”交进来，
//! 这里一处完成 V1/V2/V3/V12/V13 校验、行数与大小上限、A2UI v1.0 编译。通过才返回卡片，
//! 不通过返回 [`ViewReject`]，调用方降级为文字（或表格 + 提示）。
//!
//! 守住的底线：数字只来自 `rows`（工具结果快照，不经模型）；编译产物的组件树里没有任何数字字面量；
//! 组件只用目录 `agentone/view/v1` 里的 Column / Text / Metric / Table / Chart，不含可交互组件（本期只读，D-45）。

use an_core::{
    SourceStrength, ViewCard, ViewColumn, ViewDataMode, ViewDataRef, ViewDecision, ViewKind,
};
use serde_json::{json, Map, Value};

/// 契约版本（view-spec 第 4 节 `schema_version`）
pub const SCHEMA_VERSION: &str = "1";
/// 快照最多行数（决定 2026-12-04-view-card-g1-design；助手建议值，G1 压测后复核）
pub const MAX_ROWS: usize = 200;
/// 单卡 JSON 最大字节数（同上）
pub const MAX_CARD_BYTES: usize = 64 * 1024;
/// A2UI 协议版本与组件目录（实测见 docs/features/generative-ui/G0-engine-poc.md “A2UI 实测”）
pub const A2UI_VERSION: &str = "1.0";
pub const CATALOG_ID: &str = "agentone/view/v1";
/// 目录里允许出现的组件；前端渲染前也按同一名单预检（未知组件渲染器不报错也不画）
pub const CATALOG_COMPONENTS: [&str; 5] = ["Column", "Text", "Metric", "Table", "Chart"];
/// V12：来源是文档或陈述时，卡上必须显示的提示
pub const UNVERIFIED_NOTICE: &str = "尚无系统数据核验";
/// 线图 / 柱图至少要有的点数（V3）
pub const MIN_CHART_POINTS: usize = 3;

/// 展示决策代码交进来的材料。`kind`、列引用来自模型输出（不可信，要校验）；
/// `columns` / `rows` / `data_ref` 来自工具结果（服务端拷贝，V11）。
#[derive(Debug, Clone)]
pub struct ViewInput {
    pub view_id: String,
    pub revision: u32,
    /// 模型选的类型（字符串，白名单校验，V1）
    pub kind: String,
    pub title: String,
    pub as_of: String,
    pub caliber: String,
    pub source_strength: SourceStrength,
    pub data_mode: ViewDataMode,
    /// 数据来自哪次查询；没有就不生成（V2）
    pub data_ref: Option<ViewDataRef>,
    /// 工具结果返回的列（V13 的比对基准）
    pub columns: Vec<ViewColumn>,
    /// 工具结果的行（数据快照）
    pub rows: Vec<Map<String, Value>>,
    /// 横轴 / 分类列（模型引用，必须在 `columns` 里）
    pub category: Option<String>,
    /// 取值列（模型引用，必须在 `columns` 里）
    pub values: Vec<String>,
    pub decision: ViewDecision,
}

/// 拒绝生成图表卡的原因；调用方据此降级为文字（或表格 + 提示）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ViewReject {
    /// 类型不在白名单（V1）
    UnknownKind(String),
    /// `text` 是“只出文字”，不生成卡片
    TextOnly,
    /// 没有数据来源（V2）
    NoDataSource,
    /// 单指标 / 柱 / 折线没有指定取值列
    NoValueColumn,
    /// 快照里没有数据行
    NoRows,
    /// 点数太少，不画线 / 柱（V3）
    TooFewPoints { got: usize, min: usize },
    /// 引用了查询结果里没有的列（V13）
    UnknownColumn(String),
    /// 决策留痕里选的类型与实际类型不一致（V8）
    DecisionMismatch,
    /// 快照行数超过上限
    TooManyRows { got: usize, max: usize },
    /// 单卡 JSON 超过大小上限
    CardTooLarge { bytes: usize, max: usize },
}

impl ViewReject {
    /// 给人看的原因（日志与降级提示用）
    pub fn message(&self) -> String {
        match self {
            ViewReject::UnknownKind(k) => format!("不支持的展示类型“{k}”"),
            ViewReject::TextOnly => "这类内容用文字说明即可".into(),
            ViewReject::NoDataSource => "没有数据来源，不生成图表".into(),
            ViewReject::NoValueColumn => "没有指定要展示的数值列".into(),
            ViewReject::NoRows => "没有可展示的数据".into(),
            ViewReject::TooFewPoints { got, min } => {
                format!("只有 {got} 个数据点（至少 {min} 个才画图），用文字说明")
            }
            ViewReject::UnknownColumn(c) => format!("引用了不存在的列“{c}”"),
            ViewReject::DecisionMismatch => "选择记录与展示类型不一致".into(),
            ViewReject::TooManyRows { got, max } => format!("数据 {got} 行，超过上限 {max} 行"),
            ViewReject::CardTooLarge { bytes, max } => {
                format!("卡片 {bytes} 字节，超过上限 {max} 字节")
            }
        }
    }
}

/// 解析模型给的类型字符串（V1 白名单；精确匹配，不做大小写 / 空白宽容）
fn parse_kind(raw: &str) -> Result<ViewKind, ViewReject> {
    match raw {
        "metric" => Ok(ViewKind::Metric),
        "bar" => Ok(ViewKind::Bar),
        "line" => Ok(ViewKind::Line),
        "table" => Ok(ViewKind::Table),
        "text" => Err(ViewReject::TextOnly),
        other => Err(ViewReject::UnknownKind(other.into())),
    }
}

/// 来源强弱的白话（V10：界面不显示英文值）
fn strength_label(s: SourceStrength) -> &'static str {
    match s {
        SourceStrength::SystemExact => "系统记录（精确关联）",
        SourceStrength::SystemWindow => "系统记录（到批次或时间窗）",
        SourceStrength::Document => "文档",
        SourceStrength::Statement => "陈述或推断",
    }
}

/// 数据模式的白话（V4、CH-P8）
fn mode_label(m: ViewDataMode) -> &'static str {
    match m {
        ViewDataMode::Real => "真实数据",
        ViewDataMode::Simulated => "仿真数据",
        ViewDataMode::Mock => "模拟数据",
    }
}

/// 校验并生成图表卡（含编译好的 A2UI 消息）。
///
/// 校验顺序：类型白名单（V1）→ 数据来源（V2）→ 有数据 → 行数上限 → 列引用（V13）→
/// 点数（V3）→ 选择记录一致（V8）→ 编译 → 单卡大小上限。任何一步不过就返回原因，不生成半成品。
pub fn build_view_card(input: ViewInput) -> Result<ViewCard, ViewReject> {
    let kind = parse_kind(&input.kind)?;
    let data_ref = input.data_ref.clone().ok_or(ViewReject::NoDataSource)?;
    if input.rows.is_empty() {
        return Err(ViewReject::NoRows);
    }
    if input.rows.len() > MAX_ROWS {
        return Err(ViewReject::TooManyRows {
            got: input.rows.len(),
            max: MAX_ROWS,
        });
    }
    // V13：模型引用的列必须出现在工具结果的列集里
    let known = |key: &str| input.columns.iter().any(|c| c.key == key);
    for key in input.category.iter().chain(input.values.iter()) {
        if !known(key) {
            return Err(ViewReject::UnknownColumn(key.clone()));
        }
    }
    if matches!(kind, ViewKind::Metric | ViewKind::Bar | ViewKind::Line) && input.values.is_empty()
    {
        return Err(ViewReject::NoValueColumn);
    }
    // V3：数据点太少不画线 / 柱（由程序判定，不进模型）
    if matches!(kind, ViewKind::Bar | ViewKind::Line) && input.rows.len() < MIN_CHART_POINTS {
        return Err(ViewReject::TooFewPoints {
            got: input.rows.len(),
            min: MIN_CHART_POINTS,
        });
    }
    if input.decision.chosen != kind {
        return Err(ViewReject::DecisionMismatch);
    }

    let a2ui = compile_a2ui(&input, kind);
    let card = ViewCard {
        schema_version: SCHEMA_VERSION.into(),
        view_id: input.view_id,
        revision: input.revision,
        kind,
        title: input.title,
        as_of: input.as_of,
        caliber: input.caliber,
        source_strength: input.source_strength,
        data_mode: input.data_mode,
        data_ref,
        columns: input.columns,
        rows: input.rows,
        decision: input.decision,
        a2ui,
    };
    // 单卡大小上限：快照在 rows 与 a2ui 数据模型里各一份，所以按整张卡的 JSON 算
    let bytes = serde_json::to_vec(&card)
        .map(|v| v.len())
        .unwrap_or(usize::MAX);
    if bytes > MAX_CARD_BYTES {
        return Err(ViewReject::CardTooLarge {
            bytes,
            max: MAX_CARD_BYTES,
        });
    }
    Ok(card)
}

/// 编译成 A2UI v1.0 消息：createSurface + updateComponents + 一条 updateDataModel（path "/"）。
/// 组件树只放结构和 `@path` 绑定，数字和文字内容全部走数据模型，所以组件里没有数字字面量。
fn compile_a2ui(input: &ViewInput, kind: ViewKind) -> Vec<Value> {
    let surface = format!("view-{}", input.view_id);
    let bind = |path: &str| json!({ "@path": path });

    // 组件树
    let mut children = vec!["title", "source"];
    let mut comps = vec![
        json!({ "id": "title", "component": "Text", "text": bind("/title") }),
        json!({ "id": "source", "component": "Text", "text": bind("/source_text") }),
    ];
    // V12：文档 / 陈述类来源必须带提示
    if matches!(
        input.source_strength,
        SourceStrength::Document | SourceStrength::Statement
    ) {
        children.push("notice");
        comps.push(json!({ "id": "notice", "component": "Text", "text": UNVERIFIED_NOTICE }));
    }
    children.push("body");
    let label_of = |key: &str| -> String {
        input
            .columns
            .iter()
            .find(|c| c.key == key)
            .map(|c| c.label.clone())
            .unwrap_or_default()
    };
    comps.push(match kind {
        ViewKind::Metric => json!({
            "id": "body", "component": "Metric",
            "label": label_of(&input.values[0]),
            "value": bind("/metric"), "unit": bind("/metric_unit"),
        }),
        ViewKind::Bar | ViewKind::Line => json!({
            "id": "body", "component": "Chart",
            "mark": if kind == ViewKind::Bar { "bar" } else { "line" },
            "x": input.category.clone().unwrap_or_default(),
            "y": input.values,
            "columns": bind("/columns"), "rows": bind("/rows"),
        }),
        // Text 在入口已拒绝；这里只剩 Table
        _ => json!({ "id": "body", "component": "Table", "columns": bind("/columns"), "rows": bind("/rows") }),
    });
    comps.insert(
        0,
        json!({ "id": "root", "component": "Column", "children": children }),
    );

    // 数据模型：快照与展示文字（数字只来自 rows）
    let columns = serde_json::to_value(&input.columns).unwrap_or(Value::Null);
    let mut model = json!({
        "title": input.title,
        "as_of": input.as_of,
        "caliber": input.caliber,
        "source_text": format!(
            "截至 {} · {} · 来源：{} · {}",
            input.as_of, input.caliber, strength_label(input.source_strength), mode_label(input.data_mode)
        ),
        "columns": columns,
        "rows": input.rows,
    });
    if kind == ViewKind::Metric {
        let key = &input.values[0];
        model["metric"] = input.rows[0].get(key).cloned().unwrap_or(Value::Null);
        model["metric_unit"] = json!(input
            .columns
            .iter()
            .find(|c| &c.key == key)
            .and_then(|c| c.unit.clone())
            .unwrap_or_default());
    }

    vec![
        json!({ "version": A2UI_VERSION, "createSurface": { "surfaceId": surface, "catalogId": CATALOG_ID } }),
        json!({ "version": A2UI_VERSION, "updateComponents": { "surfaceId": surface, "components": comps } }),
        json!({ "version": A2UI_VERSION, "updateDataModel": { "surfaceId": surface, "path": "/", "value": model } }),
    ]
}
