//! RT-TPLSRC：流程模板来源——注册表版本化（#578 T1；设计 docs/template-sourcing.md §2.1）。
//! 用例定义见 docs/testing/cases/。
//!
//! 口径（方案 2026-12-04 用户批准）：
//! - 注册表是唯一权威；条目 = {template_id, version, source, promoted_at, evidence_ref, template}；
//! - 同 id 新版本 = 新条目（钉版本、不静默覆盖），旧版本保留供案例追溯；
//! - 运行时解析（get）取「最新注册版本」；未注册 id → 既有整单退回语义不变；
//! - source = builtin | data_collection。

use an_core::Role;
use an_runtime::template::{BranchSpec, JoinSpec, RouteSlots, Template, TemplateRegistry};

fn template_v(id: &str, marker: &str) -> Template {
    Template {
        id: id.into(),
        deliverable: format!("报价单-{marker}"),
        required_slots: vec!["序列号或型号".into()],
        branches: vec![BranchSpec {
            id: "damage".into(),
            capability: Role::General,
            serial_steps: vec![format!("步骤-{marker}")],
            output_required: vec!["verdict".into()],
        }],
        join: JoinSpec {
            capability: Role::General,
            writes_file: false,
        },
    }
}

fn slots(tid: &str, ok: &str) -> RouteSlots {
    // deliverable 须与注册模板一致（9.6 封闭选择口径）
    let deliverable = match tid {
        "quote" => "报价单-v2".into(),
        _ => String::new(),
    };
    RouteSlots {
        template_id: tid.into(),
        deliverable,
        slots_ok: ok.into(),
    }
}

/// RT-TPLSRC-01（Red→Green）：同 id 注册两个版本——旧版本保留（案例追溯）、
/// 运行时解析取最新版。Red 基线：现状 `TemplateRegistry::new` 对同 id 整体报
/// 「模板 id 重复」（单版本语义），两个版本无法共存。
#[test]
fn rt_tplsrc_01_same_id_versions_coexist_and_resolve_latest() {
    let v1 = template_v("quote", "v1");
    let v2 = template_v("quote", "v2");
    // 现状语义记录：new() 拒绝同 id（这是被本卡改造的旧行为）
    let old = TemplateRegistry::new(vec![v1.clone(), v2.clone()], 4);
    assert!(old.is_err(), "现状：new() 应拒绝同 id（Red 基线断言）");

    // 新口径：版本化注册，v1/v2 共存，get() 解析最新
    let mut reg = TemplateRegistry::new(vec![v1.clone()], 4).unwrap();
    let (id, ver) = reg
        .register_versioned(v2.clone(), "data_collection", "relos:conf-1")
        .unwrap();
    assert_eq!((id.as_str(), ver), ("quote", 2));

    // 运行时解析取最新版本
    assert_eq!(reg.get("quote").unwrap().deliverable, "报价单-v2");
    // 旧版本保留可追溯
    let history = reg.entries_for("quote");
    assert_eq!(history.len(), 2, "同 id 两个版本都应保留：{history:?}");
    assert_eq!(history[0].version, 1);
    assert_eq!(history[0].source, "builtin");
    assert_eq!(history[1].version, 2);
    assert_eq!(history[1].source, "data_collection");
    assert_eq!(history[1].evidence_ref, "relos:conf-1");

    // 拆分决定不受影响：命中模板仍按 id 拆分
    assert!(matches!(
        an_runtime::template::decide_split(&slots("quote", "yes"), &reg),
        an_runtime::template::SplitDecision::Split { .. }
    ));
}

/// RT-TPLSRC-02（基线补录）：未注册 id → 既有整单退回语义在版本化后不变。
#[test]
fn rt_tplsrc_02_unregistered_id_falls_back_to_single() {
    let reg = TemplateRegistry::new(vec![template_v("quote", "v1")], 4).unwrap();
    assert!(matches!(
        an_runtime::template::decide_split(&slots("no-such", "yes"), &reg),
        an_runtime::template::SplitDecision::Single { .. }
    ));
    assert!(matches!(
        an_runtime::template::decide_split(&slots("quote", "no"), &reg),
        an_runtime::template::SplitDecision::Single { .. }
    ));
    assert!(reg.get("no-such").is_none());
}

/// RT-TPLSRC-03（#578 T1：来源与留痕）：builtin 种子经版本化注册后 source=builtin；
/// 案例追溯按 (id, version) 精确取回历史版本内容（不被新版本覆盖）。
#[test]
fn rt_tplsrc_03_builtin_source_and_historical_lookup() {
    let mut reg = TemplateRegistry::new(vec![template_v("quote", "seed")], 4).unwrap();
    let entries = reg.entries_for("quote");
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].source, "builtin");
    assert_eq!(entries[0].version, 1);

    // 晋升新版本后，(quote, 1) 精确取回的仍是种子内容
    reg.register_versioned(
        template_v("quote", "promoted"),
        "data_collection",
        "relos:conf-2",
    )
    .unwrap();
    let old = reg.entry_for("quote", 1).expect("历史版本应可精确取回");
    assert_eq!(old.template.deliverable, "报价单-seed");
    let new = reg.entry_for("quote", 2).expect("新版本应可精确取回");
    assert_eq!(new.template.deliverable, "报价单-promoted");
}
