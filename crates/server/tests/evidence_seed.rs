//! RT-EVSEED（#596 U-01 补充 / #608）：SMT-03 证据种子与 alice/carol 授权种子
//! 只在 `test_fixtures=true` 时存在。生产模式（false）下读证据接口不得再惰性写入种子；
//! 已部署旧库里 4 条固定 id 的种子证据及其授权在启动时清掉，其他证据保留。

use std::sync::Arc;
use std::time::Duration;

use an_runtime::config::AppConfig;
use an_runtime::store::Store;
use an_runtime::Runtime;
use serde_json::Value;

/// 4 条固定 id 的种子证据
const SEED_IDS: [&str; 4] = [
    "ev-smt-qc-1",
    "ev-smt-fail",
    "ev-smt-exp",
    "ev-smt-revoked-src",
];

/// 构造配置；`fixtures` 控制 `[desktop] test_fixtures`
fn config(fixtures: bool) -> AppConfig {
    toml::from_str(&format!(
        "[llm]\nbase_url = \"http://127.0.0.1:9/v1\"\nmodel = \"m\"\nmax_retries = 0\n\
         [agents.general]\nenabled = false\n[agents.coding]\nenabled = false\n\
         [desktop]\ntest_fixtures = {fixtures}\n"
    ))
    .unwrap()
}

/// 在给定库文件上启动服务，返回基地址
async fn boot_at(db: &std::path::Path, fixtures: bool) -> String {
    let rt = Arc::new(Runtime::new(config(fixtures), Store::open(db).unwrap()).unwrap());
    let app = an_server::api(rt);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    format!("http://{addr}")
}

/// 搜索证据（空查询 = 全部可见证据）
async fn search(base: &str) -> Value {
    let http = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .build()
        .unwrap();
    let r = http
        .get(format!("{base}/api/desktop/v1/evidence/search?q="))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status().as_u16(), 200);
    r.json().await.unwrap()
}

fn tmp_db(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(an_core::new_id(tag));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join("an.db")
}

/// 直接数库里行数
fn count(db: &std::path::Path, sql: &str) -> i64 {
    rusqlite::Connection::open(db)
        .unwrap()
        .query_row(sql, [], |r| r.get(0))
        .unwrap()
}

/// RT-EVSEED-01：生产模式新库——证据搜索为空，且读过之后库里仍没有种子证据与 alice/carol 授权
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rt_evseed_01_prod_mode_has_no_seed_evidence() {
    let db = tmp_db("ev-seed-01");
    let base = boot_at(&db, false).await;
    let v = search(&base).await;
    assert_eq!(v["evidence"].as_array().unwrap().len(), 0, "{v}");
    // 读接口不得惰性写入
    assert_eq!(count(&db, "SELECT COUNT(*) FROM desktop_evidence"), 0);
    assert_eq!(
        count(
            &db,
            "SELECT COUNT(*) FROM desktop_evidence_grants WHERE principal_id IN ('alice','carol')"
        ),
        0
    );
}

/// RT-EVSEED-02：夹具模式仍有 4 条种子证据，每条给 alice/carol/local 授权；重复启动不重复
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rt_evseed_02_fixture_mode_keeps_seeds() {
    let db = tmp_db("ev-seed-02");
    for _ in 0..2 {
        let _ = boot_at(&db, true).await;
        assert_eq!(count(&db, "SELECT COUNT(*) FROM desktop_evidence"), 4);
        assert_eq!(
            count(&db, "SELECT COUNT(*) FROM desktop_evidence_grants"),
            12
        );
    }
}

/// RT-EVSEED-03：已部署旧库（夹具启动留下种子 + 一条自定义证据及授权），
/// 以生产模式重启后：4 条固定种子及其授权被清；自定义证据与授权保留；再次重启不报错。
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rt_evseed_03_prod_restart_purges_only_fixed_seed_ids() {
    let db = tmp_db("ev-seed-03");
    let _ = boot_at(&db, true).await;
    {
        // 证据 ACL 端点无身份头时的历史默认主体是 `alice`（identity::LEGACY_ACL_DEFAULT），
        // 所以自定义证据授权给 alice，搜索才看得到
        let conn = rusqlite::Connection::open(&db).unwrap();
        conn.execute_batch(
            "INSERT INTO desktop_evidence
               (id, task_id, title, object_label, collected_at, source_type, version, status, summary, source_body, error_message)
             VALUES ('real-ev-1','TASK-REAL','真实证据','对象','2026-12-01T00:00:00Z','手工','v1','ok','摘要','正文','');
             INSERT INTO desktop_evidence_grants (evidence_id, principal_id, revoked_at)
             VALUES ('real-ev-1','alice',NULL);",
        )
        .unwrap();
    }
    for _ in 0..2 {
        let base = boot_at(&db, false).await;
        let v = search(&base).await;
        let ids: Vec<&str> = v["evidence"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|i| i["id"].as_str())
            .collect();
        assert_eq!(ids, ["real-ev-1"], "只应剩自定义证据: {v}");
    }
    for id in SEED_IDS {
        assert_eq!(
            count(
                &db,
                &format!("SELECT COUNT(*) FROM desktop_evidence WHERE id='{id}'")
            ),
            0,
            "{id} 应被清"
        );
        assert_eq!(
            count(
                &db,
                &format!("SELECT COUNT(*) FROM desktop_evidence_grants WHERE evidence_id='{id}'")
            ),
            0,
            "{id} 的授权应被清"
        );
    }
    assert_eq!(
        count(
            &db,
            "SELECT COUNT(*) FROM desktop_evidence_grants WHERE evidence_id='real-ev-1'"
        ),
        1
    );
}
