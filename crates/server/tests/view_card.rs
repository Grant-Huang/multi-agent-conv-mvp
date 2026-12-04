//! RT-VIEW：生成式界面图表卡（#603 G1，契约 docs/contracts/view-spec.md）。
//! 用例定义见 docs/testing/cases/。
//!
//! 本文件 PR ① 只含 RT-VIEW-08（卡片落库往返）；RT-VIEW-01~07 随 `view_card.rs` 在 PR ② 加入。

use std::path::Path;

use an_core::{
    ChatCard, SourceStrength, ViewCard, ViewColumn, ViewDataMode, ViewDataRef, ViewDecision,
    ViewKind,
};
use an_runtime::store::Store;
use serde_json::{json, Map, Value};

/// 构造一张带数字快照的图表卡（数字故意含整数、小数、空值，检验往返不改类型）
fn sample_card() -> ViewCard {
    let row = |line: &str, oee: Value, output: Value| -> Map<String, Value> {
        let mut m = Map::new();
        m.insert("line".into(), json!(line));
        m.insert("oee".into(), oee);
        m.insert("output".into(), output);
        m
    };
    ViewCard {
        schema_version: "1".into(),
        view_id: "view-test-1".into(),
        revision: 1,
        kind: ViewKind::Bar,
        title: "各产线 OEE".into(),
        as_of: "2026-12-03T00:00:00-08:00".into(),
        caliber: "近 7 天加权平均".into(),
        source_strength: SourceStrength::SystemExact,
        data_mode: ViewDataMode::Simulated,
        data_ref: ViewDataRef {
            source_id: "mom.line.metrics@1".into(),
            query_id: "q-1".into(),
        },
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
            row("L3", Value::Null, json!(0)),
        ],
        decision: ViewDecision {
            rule: "categorical-x-one-value".into(),
            candidates: vec![ViewKind::Bar, ViewKind::Table],
            chosen: ViewKind::Bar,
        },
        a2ui: vec![json!({"version": "v1.0", "createSurface": {"surfaceId": "s1"}})],
    }
}

/// RT-VIEW-08：卡片经落库 → 读消息列表原样往返，重新打开数据库后仍一致（V11 快照稳定）
#[test]
fn rt_view_08_card_roundtrips_through_store_and_survives_reopen() {
    let dir = std::env::temp_dir().join(format!("an-rt-view-08-{}", an_core::new_id("t")));
    std::fs::create_dir_all(&dir).unwrap();
    let db = dir.join("an.db");
    let card = sample_card();

    let conv_id = {
        let store = Store::open(&db).unwrap();
        let conv = store.create_conversation("rt-view-08").unwrap();
        store
            .add_message_with_card(
                &conv.id,
                "assistant",
                "各产线 OEE 如下",
                &ChatCard::View { view: card.clone() },
            )
            .unwrap();
        let got = first_view(&store, &conv.id);
        assert_eq!(got, card, "写入后读回应与原卡完全一致");
        conv.id
    };

    // 重新打开数据库（模拟重启）：快照里的数字类型与空值都不变
    let store = Store::open(Path::new(&db)).unwrap();
    let got = first_view(&store, &conv_id);
    assert_eq!(got, card, "重启后读回应与原卡完全一致");
    assert_eq!(got.rows[0]["oee"], json!(85.5));
    assert_eq!(got.rows[1]["oee"], json!(78));
    assert!(got.rows[2]["oee"].is_null());
    let _ = std::fs::remove_dir_all(&dir);
}

fn first_view(store: &Store, conv_id: &str) -> ViewCard {
    match store
        .list_message_views(conv_id, None)
        .unwrap()
        .into_iter()
        .find_map(|m| m.card)
        .expect("应有图表卡")
    {
        ChatCard::View { view } => view,
        other => panic!("应是 View 卡：{other:?}"),
    }
}
