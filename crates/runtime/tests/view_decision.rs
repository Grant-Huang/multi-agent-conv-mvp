//! RT-VIEWDEC-01～05：对话前台展示决策「文字还是图表」（#604 G1，第 4 线）。
//! 用例定义见 docs/testing/cases/RT-VIEWDEC-*.yaml；规则层形状表的补充单测在 src/view_decision.rs。
//!
//! 用假的 OpenAI 兼容服务按 schema 名返回脚本内容（与 server/tests/front_thinking.rs 同法）。

use std::sync::{Arc, Mutex};

use an_core::{SourceStrength, ViewColumn, ViewDataMode, ViewDataRef, ViewKind};
use an_llm::LlmConfig;
use an_runtime::config::AppConfig;
use an_runtime::store::Store;
use an_runtime::view_card::UNVERIFIED_NOTICE;
use an_runtime::view_decision::{
    decide_view, rule_candidates, ViewMaterial, ViewOutcome, ViewSource,
};
use an_runtime::Runtime;
use axum::response::IntoResponse;
use axum::routing::post;
use axum::Json;
use serde_json::{json, Map, Value};

/// 脚本：schema 名（普通对话为空串）→ 模型输出
type Script = Arc<dyn Fn(&str) -> String + Send + Sync>;

/// 假模型服务：记录请求体，按脚本返回流式结果
struct MockLlm {
    base: String,
    requests: Arc<Mutex<Vec<Value>>>,
}

impl MockLlm {
    async fn start(script: Script) -> Self {
        let requests: Arc<Mutex<Vec<Value>>> = Arc::default();
        let log = requests.clone();
        let app = axum::Router::new().route(
            "/v1/chat/completions",
            post(move |Json(req): Json<Value>| {
                let log = log.clone();
                let script = script.clone();
                async move {
                    let schema = req["response_format"]["json_schema"]["name"]
                        .as_str()
                        .unwrap_or("")
                        .to_string();
                    log.lock().unwrap().push(req.clone());
                    let content = script(&schema);
                    let chunk =
                        json!({"choices":[{"delta":{"content":content},"finish_reason":"stop"}]});
                    (
                        [(axum::http::header::CONTENT_TYPE, "text/event-stream")],
                        format!("data: {chunk}\n\ndata: [DONE]\n\n"),
                    )
                        .into_response()
                }
            }),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        Self {
            base: format!("http://{addr}/v1"),
            requests,
        }
    }

    /// 某 schema 的全部请求（按发送顺序）
    fn calls(&self, schema: &str) -> Vec<Value> {
        self.requests
            .lock()
            .unwrap()
            .iter()
            .filter(|r| r["response_format"]["json_schema"]["name"].as_str() == Some(schema))
            .cloned()
            .collect()
    }
}

fn llm(base: &str) -> an_llm::LlmClient {
    an_llm::LlmClient::new(LlmConfig {
        base_url: base.into(),
        api_key: String::new(),
        api_key_env: None,
        model: "scripted".into(),
        temperature: 0.2,
        max_tokens: None,
        timeout_secs: 5,
        structured_mode: Default::default(),
        max_retries: 0,
        decision_max_tokens: None,
        generation_timeout_secs: None,
    })
    .unwrap()
}

fn col(key: &str, label: &str, unit: Option<&str>) -> ViewColumn {
    ViewColumn {
        key: key.into(),
        label: label.into(),
        unit: unit.map(Into::into),
    }
}

/// 带来源的时间序列：近 5 天 OEE（时间列 day，数值列 oee）
fn timeseries() -> ViewMaterial {
    ViewMaterial {
        view_id: "view-d1".into(),
        revision: 1,
        title: "近 5 天 OEE".into(),
        as_of: "2026-12-04T00:00:00-08:00".into(),
        caliber: "日加权平均".into(),
        source_strength: SourceStrength::SystemExact,
        data_mode: ViewDataMode::Simulated,
        data_ref: Some(ViewDataRef {
            source_id: "mom.line.metrics@1".into(),
            query_id: "q-d1".into(),
        }),
        columns: vec![col("day", "日期", None), col("oee", "OEE", Some("%"))],
        rows: [
            ("2026-11-30", 85.5),
            ("2026-12-01", 78.0),
            ("2026-12-02", 91.25),
            ("2026-12-03", 64.0),
            ("2026-12-04", 70.5),
        ]
        .iter()
        .map(|(d, v)| {
            let mut m = Map::new();
            m.insert("day".into(), json!(d));
            m.insert("oee".into(), json!(v));
            m
        })
        .collect(),
    }
}

/// 带来源的分类数据：5 条产线 × 2 个数值列
fn categorical() -> ViewMaterial {
    ViewMaterial {
        view_id: "view-c1".into(),
        revision: 1,
        title: "各产线 OEE".into(),
        as_of: "2026-12-04T00:00:00-08:00".into(),
        caliber: "近 7 天加权平均".into(),
        source_strength: SourceStrength::SystemExact,
        data_mode: ViewDataMode::Simulated,
        data_ref: Some(ViewDataRef {
            source_id: "mom.line.metrics@1".into(),
            query_id: "q-c1".into(),
        }),
        columns: vec![
            col("line", "产线", None),
            col("oee", "OEE", Some("%")),
            col("output", "产量", Some("件")),
        ],
        rows: [
            ("L1", 85.5, 1200),
            ("L2", 78.0, 900),
            ("L3", 91.25, 1500),
            ("L4", 64.0, 700),
            ("L5", 70.5, 800),
        ]
        .iter()
        .map(|(l, o, p)| {
            let mut m = Map::new();
            m.insert("line".into(), json!(l));
            m.insert("oee".into(), json!(o));
            m.insert("output".into(), json!(p));
            m
        })
        .collect(),
    }
}

/// RT-VIEWDEC-01（REQ-generative-ui-01）：有来源的数据得到 ViewSpec。
/// 时间序列 → 规则候选 text/line/table，模型选 line → 生成图表卡；
/// 留痕（V8）齐、快照逐字来自服务端（V11/D-19）、选择 schema 无数值字段且 kind 枚举限于候选。
#[tokio::test]
async fn rt_viewdec_01_sourced_series_builds_view_card() {
    let mock = MockLlm::start(Arc::new(|schema| match schema {
        "view_choice" => json!({
            "kind": "line", "title": "近 5 天 OEE 走势",
            "category": "day", "values": ["oee"], "reason": "时间序列适合折线"
        })
        .to_string(),
        _ => String::new(),
    }))
    .await;
    let m = timeseries();

    let (rule, candidates) = rule_candidates(&m);
    assert_eq!(rule, "time_series");
    assert_eq!(
        candidates,
        vec![ViewKind::Text, ViewKind::Line, ViewKind::Table]
    );

    let outcome = decide_view(&m, &llm(&mock.base), "conv-d1", None).await;
    let ViewOutcome::Card(card) = outcome else {
        panic!("有来源的数据应生成图表卡：{outcome:?}")
    };
    assert_eq!(card.kind, ViewKind::Line);
    // V8 留痕：规则、候选、选择随卡可查
    assert_eq!(card.decision.rule, "time_series");
    assert_eq!(
        card.decision.candidates,
        vec![ViewKind::Text, ViewKind::Line, ViewKind::Table]
    );
    assert_eq!(card.decision.chosen, ViewKind::Line);
    // V11/D-19：快照逐字来自服务端拷贝，模型没有经手数字
    assert_eq!(card.rows, m.rows);
    assert_eq!(card.data_ref.source_id, "mom.line.metrics@1");
    assert_eq!(card.columns, m.columns);
    assert!(!card.a2ui.is_empty(), "A2UI 消息应在生成时编译好");

    // D-19：选择请求的 schema 无数值字段；kind 枚举限于规则候选
    let reqs = mock.calls("view_choice");
    assert_eq!(reqs.len(), 1, "选择只调用一次模型");
    let schema = &reqs[0]["response_format"]["json_schema"]["schema"];
    let kinds: Vec<&str> = schema["properties"]["kind"]["enum"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    assert_eq!(
        kinds,
        vec!["text", "line", "table"],
        "kind 枚举必须限于候选"
    );
    let numeric_type = |v: &Value| {
        matches!(
            v.get("type").and_then(|t| t.as_str()),
            Some("number") | Some("integer")
        ) || matches!(
            v.get("items")
                .and_then(|i| i.get("type"))
                .and_then(|t| t.as_str()),
            Some("number") | Some("integer")
        )
    };
    for (k, v) in schema["properties"].as_object().unwrap() {
        assert!(
            !numeric_type(v),
            "字段 {k} 不得是数值类型（D-19：模型输出里没有放数字的地方）"
        );
    }
}

/// RT-VIEWDEC-02（REQ-generative-ui-02）：无来源的数字回退为文字。
/// 材料带数字但没有 data_ref → 规则只给 text，不调用模型，结局带「尚无系统数据核验」提示。
#[tokio::test]
async fn rt_viewdec_02_no_source_falls_back_to_text_without_model_call() {
    let mock = MockLlm::start(Arc::new(|_| String::new())).await;
    let mut m = timeseries();
    m.data_ref = None;

    let (rule, candidates) = rule_candidates(&m);
    assert_eq!(rule, "no_source");
    assert_eq!(
        candidates,
        vec![ViewKind::Text],
        "无来源只给 text 候选（V2/D-19）"
    );

    let outcome = decide_view(&m, &llm(&mock.base), "conv-d2", None).await;
    let ViewOutcome::Text {
        rule,
        candidates,
        notice,
    } = outcome
    else {
        panic!("无来源应回退文字：{outcome:?}")
    };
    assert_eq!(rule, "no_source");
    assert_eq!(candidates, vec![ViewKind::Text]);
    assert!(notice, "V2：无来源的材料要提示「尚无系统数据核验」");
    assert!(
        mock.calls("view_choice").is_empty(),
        "规则已判定，不得调用模型选择"
    );
}

/// RT-VIEWDEC-03（REQ-generative-ui-13）：数据少于 3 个数时只回文字，留痕可查。
/// 2 行快照 → 候选只含 text（V3，柱/线需要至少 3 点），结局里规则、候选可复盘。
#[tokio::test]
async fn rt_viewdec_03_fewer_than_three_points_is_text_only_with_trace() {
    let mock = MockLlm::start(Arc::new(|schema| match schema {
        // 即使模型想画柱图，规则也不该给它机会
        "view_choice" => {
            json!({"kind":"bar","title":"t","category":"day","values":["oee"],"reason":"r"})
                .to_string()
        }
        _ => String::new(),
    }))
    .await;
    let mut m = timeseries();
    m.rows.truncate(2); // 只有 2 个数

    let (rule, candidates) = rule_candidates(&m);
    assert_eq!(rule, "few_points");
    assert_eq!(
        candidates,
        vec![ViewKind::Text],
        "少于 3 个数只给 text（V3）"
    );

    let outcome = decide_view(&m, &llm(&mock.base), "conv-d3", None).await;
    let ViewOutcome::Text {
        rule,
        candidates,
        notice,
    } = outcome
    else {
        panic!("少于 3 个数应只回文字：{outcome:?}")
    };
    assert_eq!(rule, "few_points");
    assert_eq!(candidates, vec![ViewKind::Text], "留痕可查：候选只含 text");
    assert!(!notice, "有来源的材料不需要核验提示");
    assert!(
        mock.calls("view_choice").is_empty(),
        "规则已判定只回文字，不得调用模型"
    );
}

/// RT-VIEWDEC-04（REQ-generative-ui-02 / V13）：模型引用快照里不存在的列 → 拒绝生成、降级文字。
/// schema 枚举之外的第二道校验（对话前台侧执行位）：解析后比对快照列集。
#[tokio::test]
async fn rt_viewdec_04_unknown_column_reference_rejects_to_text() {
    let mock = MockLlm::start(Arc::new(|schema| match schema {
        // factory 列不在快照列集里（PromptOnly 等无语法约束模式下模型可能输出）
        "view_choice" => json!({
            "kind": "bar", "title": "各产线 OEE",
            "category": "factory", "values": ["oee"], "reason": "按产线画柱图"
        })
        .to_string(),
        _ => String::new(),
    }))
    .await;
    let m = categorical();

    let outcome = decide_view(&m, &llm(&mock.base), "conv-d4", None).await;
    let ViewOutcome::Rejected { reason } = outcome else {
        panic!("未知列引用应被拒绝：{outcome:?}")
    };
    assert!(reason.contains("factory"), "拒绝原因应指明未知列：{reason}");
    assert_eq!(
        mock.calls("view_choice").len(),
        1,
        "拒绝发生在解析后校验，不再重试"
    );
}

/// RT-VIEWDEC-05（REQ-generative-ui-01/02）：对话前台整轮——respond 回答按材料带卡 / 提示 / 保持原样。
struct FixedSource {
    m: Option<ViewMaterial>,
}

impl ViewSource for FixedSource {
    fn view_material(
        &self,
        _conversation_id: &str,
        _user_text: &str,
    ) -> anyhow::Result<Option<ViewMaterial>> {
        Ok(self.m.clone())
    }
}

/// 构造 Runtime：全部角色走假服务（与 server/tests/front_thinking.rs 同法）
fn runtime(base: &str) -> Runtime {
    let dir = std::env::temp_dir().join(an_core::new_id("view-decision"));
    let text = format!(
        r#"
[llm]
base_url = "{base}"
model = "scripted"
max_retries = 0
timeout_secs = 5
[backends.local]
kind = "openai"
base_url = "{base}"
[routing]
conversation = "local"
router = "local"
general = "local"
reviewer = "local"
[agents.general]
workspace_dir = "{dir}"
[agents.coding]
enabled = false
[acp]
auto_detect = false
"#,
        base = base,
        dir = dir.display()
    );
    let (config, _unknown) = AppConfig::parse(&text).unwrap();
    Runtime::new(
        config,
        Store::open(std::path::Path::new(":memory:")).unwrap(),
    )
    .unwrap()
}

#[tokio::test]
async fn rt_viewdec_05_conversation_attaches_card_notices_and_keeps_plain_replies() {
    let mock = MockLlm::start(Arc::new(|schema| match schema {
        "turn_decision" => json!({
            "action": "respond", "question": "", "task_goal": "",
            "task_id": "", "follow_up_kind": "", "change": "", "reason": "直接回答"
        })
        .to_string(),
        "view_choice" => json!({
            "kind": "line", "title": "近 5 天 OEE 走势",
            "category": "day", "values": ["oee"], "reason": "时间序列适合折线"
        })
        .to_string(),
        // 普通回复（无 schema 的对话请求）
        _ => "本周 OEE 先降后升，整体平稳。".to_string(),
    }))
    .await;
    let rt = runtime(&mock.base);
    rt.store.create_conversation("测试").unwrap();
    let conv_id = rt
        .store
        .list_conversations()
        .unwrap()
        .first()
        .unwrap()
        .id
        .clone();

    // ① 有来源的材料 → 回答消息带 ChatCard::View
    rt.conversation.set_view_source(Arc::new(FixedSource {
        m: Some(timeseries()),
    }));
    let outcome = rt
        .conversation
        .handle_message(&conv_id, "看下最近 OEE 走势")
        .await
        .unwrap();
    let views = rt.store.list_message_views(&conv_id, None).unwrap();
    let assistant = views
        .iter()
        .find(|v| v.message.role == "assistant" && v.message.id == outcome.reply.id)
        .unwrap_or_else(|| panic!("本轮回答应落库：{}", outcome.reply.id));
    let Some(an_core::ChatCard::View { view }) = &assistant.card else {
        panic!("有来源材料时回答应带图表卡：{:?}", assistant.card)
    };
    assert_eq!(view.kind, ViewKind::Line);
    assert_eq!(view.decision.chosen, ViewKind::Line);
    assert_eq!(view.rows, timeseries().rows, "快照逐字来自服务端（V11）");

    // ② 无来源的材料 → 无卡，回答追加「尚无系统数据核验」（V2）
    let mut no_src = timeseries();
    no_src.data_ref = None;
    rt.conversation
        .set_view_source(Arc::new(FixedSource { m: Some(no_src) }));
    let outcome = rt
        .conversation
        .handle_message(&conv_id, "再看一次")
        .await
        .unwrap();
    assert!(
        outcome.reply.content.contains(UNVERIFIED_NOTICE),
        "无来源材料时回答应注明：{}",
        outcome.reply.content
    );
    let views = rt.store.list_message_views(&conv_id, None).unwrap();
    assert!(
        views
            .iter()
            .find(|v| v.message.id == outcome.reply.id)
            .unwrap()
            .card
            .is_none(),
        "无来源不得生成图表卡"
    );

    // ③ 无材料 → 行为与现在完全一致：无卡、不追加提示
    rt.conversation
        .set_view_source(Arc::new(FixedSource { m: None }));
    let outcome = rt
        .conversation
        .handle_message(&conv_id, "谢谢")
        .await
        .unwrap();
    assert!(
        !outcome.reply.content.contains(UNVERIFIED_NOTICE),
        "无材料时不追加核验提示：{}",
        outcome.reply.content
    );
    let views = rt.store.list_message_views(&conv_id, None).unwrap();
    assert!(
        views
            .iter()
            .find(|v| v.message.id == outcome.reply.id)
            .unwrap()
            .card
            .is_none(),
        "无材料时不生成图表卡"
    );
}
