//! S2 轨迹对比（#685）：本仓 DES（an-des）开环轨迹导出。
//!
//! 用法：`cargo run -p an-des --example dump_trajectory -- <seed> <pattern> <start> <horizon>`
//! 输出归一化 JSON 到 stdout：事件按 (occurred_at, id) 排序，业务字段平铺，
//! 供与 MOM-MCP mom-des 的导出做语义级对比（协议见 #685）。

use std::io::Write;

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() != 4 {
        anyhow::bail!("用法: dump_trajectory <seed> <pattern> <start_minute> <horizon_minutes>");
    }
    let seed: u64 = args[0].parse()?;
    let pattern = match args[1].as_str() {
        "script" => an_des::Pattern::Script,
        "unconstrained" => an_des::Pattern::Unconstrained,
        "quiet" => an_des::Pattern::Quiet,
        "cascade" => an_des::Pattern::Cascade,
        "decoy" => an_des::Pattern::Decoy,
        other => anyhow::bail!(
            "暂不支持 pattern: {other}（对比协议用 script/unconstrained/cascade/decoy）"
        ),
    };
    let start: u64 = args[2].parse()?;
    let horizon: u64 = args[3].parse()?;
    let scenario = an_des::ScenarioConfig {
        seed,
        pattern,
        start_minute: start,
        horizon_minutes: horizon,
        mechanisms: None,
    };
    let factory = an_des::FactoryConfig::line_b_default();
    let run = an_des::run_open_loop(&factory, &scenario)?;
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
    let out = serde_json::json!({
        "engine": "an-des",
        "crate_version": env!("CARGO_PKG_VERSION"),
        "seed": seed,
        "pattern": args[1],
        "start_minute": start,
        "horizon_minutes": horizon,
        "event_count": events.len(),
        "events": events,
        "truth_alarms": truth,
    });
    std::io::stdout().write_all(serde_json::to_string_pretty(&out)?.as_bytes())?;
    Ok(())
}
