//! S2 轨迹对比（#685）本仓侧：确定性断言 + 可选的证据轨迹导出。
//!
//! - 常规跑（CI/本地）：断言同输入两次运行逐字节相同（DES 设计 §4.5、RT-DES-01 口径）。
//! - `S2_DUMP=1` 时额外把归一化轨迹写到 `docs/testing/evidence/s2-an-des-<pattern>-seed<seed>.json`
//!   （供与 MOM-MCP mom-des 的导出做语义级对比；协议见 #685）。CI 不设该变量，不产生文件。

use std::fs;

fn run_json(seed: u64, pattern: an_des::Pattern, start: u64, horizon: u64) -> serde_json::Value {
    let scenario = an_des::ScenarioConfig {
        seed,
        pattern,
        start_minute: start,
        horizon_minutes: horizon,
        mechanisms: None,
    };
    let run = an_des::run_open_loop(&an_des::FactoryConfig::line_b_default(), &scenario).unwrap();
    let events: Vec<serde_json::Value> = run
        .events
        .iter()
        .map(|e| {
            serde_json::json!({
                "minute": e.occurred_at,
                "kind": e.kind,
                "source": e.source,
                "asset": e.asset,
                "batch": e.batch,
                "customer": e.customer,
                "payload": e.payload,
            })
        })
        .collect();
    let truth: Vec<serde_json::Value> = run
        .truth
        .alarms
        .iter()
        .map(|a| {
            serde_json::json!({
                "kind": a.kind,
                "asset": a.asset,
                "root_causes": a.root_causes,
            })
        })
        .collect();
    serde_json::json!({
        "engine": "an-des",
        "crate_version": env!("CARGO_PKG_VERSION"),
        "seed": seed,
        "start_minute": start,
        "horizon_minutes": horizon,
        "event_count": events.len(),
        "events": events,
        "truth_alarms": truth,
    })
}

fn p0() -> serde_json::Value {
    run_json(1, an_des::Pattern::Script, 497, 240)
}

fn dynamic() -> serde_json::Value {
    run_json(7, an_des::Pattern::Unconstrained, 497, 240)
}

#[test]
fn s2_same_input_yields_byte_identical_trajectory() {
    // 协议断言 ③（同输入重放一致）的本仓侧半边。
    let a = serde_json::to_string(&p0()).unwrap();
    let b = serde_json::to_string(&p0()).unwrap();
    assert_eq!(a, b, "P0 Script 同输入必须逐字节相同");
    let c = serde_json::to_string(&dynamic()).unwrap();
    let d = serde_json::to_string(&dynamic()).unwrap();
    assert_eq!(c, d, "动态模式同输入必须逐字节相同");
}

#[test]
fn s2_dump_evidence_trajectories_when_enabled() {
    if std::env::var("S2_DUMP").as_deref() != Ok("1") {
        return;
    }
    fs::create_dir_all("docs/testing/evidence").unwrap();
    for (name, value) in [("p0-seed1", p0()), ("dynamic-seed7", dynamic())] {
        let path = format!("docs/testing/evidence/s2-an-des-{name}.json");
        fs::write(&path, serde_json::to_string_pretty(&value).unwrap() + "\n").unwrap();
        println!("写入 {path}");
    }
}
