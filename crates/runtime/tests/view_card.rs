//! RT-VIEW-01~07：图表卡生成与校验（#603 G1 PR ②，契约 docs/contracts/view-spec.md）。
//! 用例定义见 docs/testing/cases/；RT-VIEW-08（落库往返）在 crates/server/tests/view_card.rs。

use an_core::{SourceStrength, ViewColumn, ViewDataMode, ViewDataRef, ViewDecision, ViewKind};
use an_runtime::view_card::{
    build_view_card, ViewInput, ViewReject, CATALOG_COMPONENTS, CATALOG_ID, MAX_CARD_BYTES,
    MAX_ROWS, UNVERIFIED_NOTICE,
};
use serde_json::{json, Map, Value};

fn row(line: &str, oee: Value, output: Value) -> Map<String, Value> {
    let mut m = Map::new();
    m.insert("line".into(), json!(line));
    m.insert("oee".into(), oee);
    m.insert("output".into(), output);
    m
}

/// 一份合格的输入：5 条产线、柱图、系统精确来源
fn base() -> ViewInput {
    ViewInput {
        view_id: "view-t".into(),
        revision: 1,
        kind: "bar".into(),
        title: "各产线 OEE".into(),
        as_of: "2026-12-03T00:00:00-08:00".into(),
        caliber: "近 7 天加权平均".into(),
        source_strength: SourceStrength::SystemExact,
        data_mode: ViewDataMode::Simulated,
        data_ref: Some(ViewDataRef {
            source_id: "mom.line.metrics@1".into(),
            query_id: "q-1".into(),
        }),
        columns: vec![
            ViewColumn {
                key: "line".into(),
                label: "产线".into(),
                unit: None,
            },
            ViewColumn {
                key: "oee".into(),
                label: "OEE".into(),
                unit: Some("%".into()),
            },
            ViewColumn {
                key: "output".into(),
                label: "产量".into(),
                unit: Some("件".into()),
            },
        ],
        rows: vec![
            row("L1", json!(85.5), json!(1200)),
            row("L2", json!(78), json!(900)),
            row("L3", json!(91.25), json!(1500)),
            row("L4", json!(64), json!(700)),
            row("L5", json!(70.5), json!(800)),
        ],
        category: Some("line".into()),
        values: vec!["oee".into()],
        decision: ViewDecision {
            rule: "categorical-x-one-value".into(),
            candidates: vec![ViewKind::Bar, ViewKind::Table],
            chosen: ViewKind::Bar,
        },
    }
}

/// 递归找 JSON 里所有数字字面量
fn has_number(v: &Value) -> bool {
    match v {
        Value::Number(_) => true,
        Value::Array(a) => a.iter().any(has_number),
        Value::Object(o) => o.values().any(has_number),
        _ => false,
    }
}

/// 取所有 updateComponents 里的组件
fn components(a2ui: &[Value]) -> Vec<Value> {
    a2ui.iter()
        .filter_map(|m| m["updateComponents"]["components"].as_array())
        .flatten()
        .cloned()
        .collect()
}

/// RT-VIEW-01（V1）：不在白名单的类型一律拒绝，模型不能夹带 HTML / 脚本 / 引擎配置
#[test]
fn rt_view_01_unknown_kind_is_rejected() {
    for bad in ["pie", "<script>alert(1)</script>", "vega-lite", "", "BAR "] {
        let mut i = base();
        i.kind = bad.into();
        assert_eq!(
            build_view_card(i).unwrap_err(),
            ViewReject::UnknownKind(bad.into()),
            "类型 {bad:?} 应被拒绝"
        );
    }
}

/// RT-VIEW-02（V2）：没有数据来源不出图；有来源但没有数据行也不出图
#[test]
fn rt_view_02_no_data_source_no_card() {
    let mut i = base();
    i.data_ref = None;
    assert_eq!(build_view_card(i).unwrap_err(), ViewReject::NoDataSource);
    let mut i = base();
    i.rows.clear();
    assert_eq!(build_view_card(i).unwrap_err(), ViewReject::NoRows);
}

/// RT-VIEW-03（V3）：少于 3 个点不画线 / 柱（程序判，不进模型）；3 个点可以；单指标卡 1 行即可
#[test]
fn rt_view_03_fewer_than_three_points_is_text_only() {
    for kind in ["bar", "line"] {
        let mut i = base();
        i.kind = kind.into();
        i.decision.chosen = if kind == "bar" {
            ViewKind::Bar
        } else {
            ViewKind::Line
        };
        i.rows.truncate(2);
        assert_eq!(
            build_view_card(i).unwrap_err(),
            ViewReject::TooFewPoints { got: 2, min: 3 },
            "{kind} 只有 2 个点应拒绝"
        );
    }
    let mut i = base();
    i.rows.truncate(3);
    assert!(build_view_card(i).is_ok(), "3 个点可以画图");
    let mut i = base();
    i.kind = "metric".into();
    i.decision.chosen = ViewKind::Metric;
    i.rows.truncate(1);
    i.category = None;
    assert!(build_view_card(i).is_ok(), "单指标卡 1 行即可");
}

/// RT-VIEW-04（V13）：引用查询结果里没有的列 → 拒绝（防模型编造列）
#[test]
fn rt_view_04_unknown_column_is_rejected() {
    let mut i = base();
    i.category = Some("nope".into());
    assert_eq!(
        build_view_card(i).unwrap_err(),
        ViewReject::UnknownColumn("nope".into())
    );
    let mut i = base();
    i.values = vec!["oee".into(), "ghost".into()];
    assert_eq!(
        build_view_card(i).unwrap_err(),
        ViewReject::UnknownColumn("ghost".into())
    );
}

/// RT-VIEW-05：超过行数上限、或单卡超过大小上限 → 拒绝（调用方降级为“表格 + 提示”）
#[test]
fn rt_view_05_row_and_size_limits() {
    let mut i = base();
    i.rows = (0..MAX_ROWS)
        .map(|n| row(&format!("L{n}"), json!(n), json!(n)))
        .collect();
    assert!(build_view_card(i).is_ok(), "恰好 {MAX_ROWS} 行可以");
    let mut i = base();
    i.rows = (0..=MAX_ROWS)
        .map(|n| row(&format!("L{n}"), json!(n), json!(n)))
        .collect();
    assert_eq!(
        build_view_card(i).unwrap_err(),
        ViewReject::TooManyRows {
            got: MAX_ROWS + 1,
            max: MAX_ROWS
        }
    );
    // 行数不超，但每行很长 → 单卡 JSON 超过上限
    let mut i = base();
    let long = "x".repeat(2000);
    i.rows = (0..MAX_ROWS)
        .map(|n| row(&format!("{long}{n}"), json!(n), json!(n)))
        .collect();
    match build_view_card(i).unwrap_err() {
        ViewReject::CardTooLarge { bytes, max } => {
            assert!(bytes > max);
            assert_eq!(max, MAX_CARD_BYTES);
        }
        other => panic!("应是 CardTooLarge：{other:?}"),
    }
}

/// RT-VIEW-06（V1、V2、D-45）：编译产物只含目录内组件；组件树里没有数字字面量；
/// 数据模型里的快照与输入逐行一致（数字只来自 rows）
#[test]
fn rt_view_06_compiled_output_is_catalog_only_and_number_free() {
    for kind in ["metric", "bar", "line", "table"] {
        let mut i = base();
        i.kind = kind.into();
        i.decision.chosen = match kind {
            "metric" => ViewKind::Metric,
            "bar" => ViewKind::Bar,
            "line" => ViewKind::Line,
            _ => ViewKind::Table,
        };
        if kind == "metric" {
            i.rows.truncate(1);
            i.category = None;
        }
        let input_rows = i.rows.clone();
        let card = build_view_card(i).unwrap_or_else(|e| panic!("{kind}: {e:?}"));
        let a2ui = &card.a2ui;
        // 协议与目录
        assert_eq!(a2ui[0]["version"], "1.0");
        assert_eq!(a2ui[0]["createSurface"]["catalogId"], CATALOG_ID);
        assert!(
            a2ui.iter().all(|m| m["version"] == "1.0"),
            "每条消息都是协议 1.0"
        );
        // 只含目录内组件；没有可交互组件
        let comps = components(a2ui);
        assert!(!comps.is_empty());
        for c in &comps {
            let name = c["component"].as_str().expect("组件有名字");
            assert!(
                CATALOG_COMPONENTS.contains(&name),
                "{kind}: 组件 {name} 不在目录里"
            );
            assert!(!["Button", "TextField"].contains(&name));
        }
        // 组件树里没有数字字面量
        assert!(
            !comps.iter().any(has_number),
            "{kind}: 组件树里出现了数字字面量"
        );
        // 快照经 updateDataModel 进入，与输入逐行一致
        let model = a2ui
            .iter()
            .find_map(|m| m.get("updateDataModel"))
            .expect("有数据模型消息");
        assert_eq!(model["path"], "/");
        assert_eq!(
            model["value"]["rows"],
            json!(input_rows),
            "{kind}: 快照应与输入一致"
        );
        assert_eq!(card.rows, input_rows);
    }
}

/// RT-VIEW-07（V12）：来源是文档或陈述 → 卡上带“尚无系统数据核验”；系统记录不带
#[test]
fn rt_view_07_unverified_sources_carry_notice() {
    let has_notice = |strength: SourceStrength| -> bool {
        let mut i = base();
        i.source_strength = strength;
        let card = build_view_card(i).unwrap();
        components(&card.a2ui)
            .iter()
            .any(|c| c["component"] == "Text" && c["text"] == UNVERIFIED_NOTICE)
    };
    assert!(has_notice(SourceStrength::Document));
    assert!(has_notice(SourceStrength::Statement));
    assert!(!has_notice(SourceStrength::SystemExact));
    assert!(!has_notice(SourceStrength::SystemWindow));
}
