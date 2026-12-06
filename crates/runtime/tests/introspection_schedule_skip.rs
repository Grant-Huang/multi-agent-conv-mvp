//! RT-INT-30（#736）：重启后的定时首跑要过 `should_run_schedule` 闸。
//! 距上次完成不足 `schedule_hours` → 重启后不产生新的 `introspection.job_start`
//! （以 `introspection_jobs` 新行数为断言，`job_start` 在任务行创建后立即记录）；
//! 超过 → 照常触发。手动触发 `/api/introspection/run` 不走本循环，行为不变
//! （由既有手动触发用例覆盖）。

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use an_runtime::config::AppConfig;
use an_runtime::store::Store;
use an_runtime::Runtime;

fn config() -> AppConfig {
    toml::from_str(
        "[llm]\nbase_url = \"http://127.0.0.1:9/v1\"\nmodel = \"m\"\nmax_retries = 0\n\
         [agents.general]\nenabled = false\n[agents.coding]\nenabled = false\n\
         [acp]\nauto_detect = false\n\
         [introspection]\nenabled = true\nschedule_hours = 1\n",
    )
    .unwrap()
}

fn job_count(db: &Path) -> i64 {
    let conn = rusqlite::Connection::open(db).unwrap();
    conn.query_row("SELECT COUNT(*) FROM introspection_jobs", [], |r| r.get(0))
        .unwrap()
}

/// 用公共 API 造一轮已完成任务（finished_at = 完成时刻）
fn seed_done_job(rt: &Runtime) {
    let job = rt
        .store
        .introspection_acquire_job("schedule", "{}", "seed", "9999-12-31T00:00:00.000Z")
        .unwrap()
        .expect("新库无租约，应能领取");
    rt.store
        .introspection_finish_job(&job.id, "done", None)
        .unwrap();
}

/// 把最近一次 done 任务的 finished_at 回拨 hours_ago 小时（模拟"上次完成在很久以前"）
fn backdate_last_finished(db: &Path, hours_ago: i64) {
    let conn = rusqlite::Connection::open(db).unwrap();
    conn.execute(
        "UPDATE introspection_jobs SET finished_at = datetime('now', ?1) WHERE state = 'done'",
        [format!("-{hours_ago} hours")],
    )
    .unwrap();
}

async fn wait_for(cond: impl Fn() -> bool, secs: u64) -> bool {
    for _ in 0..secs * 10 {
        if cond() {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    cond()
}

fn restart(db: &Path) -> Arc<Runtime> {
    let rt = Arc::new(Runtime::new(config(), Store::open(db).unwrap()).unwrap());
    rt.start_background();
    rt
}

/// 距上次完成 1 小时内重启（schedule_hours = 1）：首跑必须被闸掉，无新任务行
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rt_int_30_restart_within_schedule_hours_skips_first_tick() {
    let dir = std::env::temp_dir().join(an_core::new_id("an-int-skip"));
    std::fs::create_dir_all(&dir).unwrap();
    let db = dir.join("an.db");

    let first = Arc::new(Runtime::new(config(), Store::open(&db).unwrap()).unwrap());
    seed_done_job(&first);
    drop(first);

    let before = job_count(&db);
    let rt = restart(&db);
    // 现行实现首 tick 立即跑（Red）；修复后必须跳过
    let skipped = wait_for(|| job_count(&db) == before, 3).await;
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(
        skipped && job_count(&db) == before,
        "距上次完成不足 schedule_hours，重启后的定时首跑不应产生新任务（job_start）；\
         实际任务数 {before} -> {}",
        job_count(&db)
    );
    rt.registry.wake();
    let _ = std::fs::remove_dir_all(&dir);
}

/// 上次完成已超过 schedule_hours（回拨 2 小时）：重启后首跑照常触发
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rt_int_30_restart_after_schedule_hours_still_triggers() {
    let dir = std::env::temp_dir().join(an_core::new_id("an-int-run"));
    std::fs::create_dir_all(&dir).unwrap();
    let db = dir.join("an.db");

    let first = Arc::new(Runtime::new(config(), Store::open(&db).unwrap()).unwrap());
    seed_done_job(&first);
    drop(first);
    backdate_last_finished(&db, 2);

    let before = job_count(&db);
    let rt = restart(&db);
    let triggered = wait_for(|| job_count(&db) > before, 8).await;
    assert!(
        triggered,
        "距上次完成已超过 schedule_hours，重启后的定时首跑应照常触发（job_start）"
    );
    rt.registry.wake();
    let _ = std::fs::remove_dir_all(&dir);
}
