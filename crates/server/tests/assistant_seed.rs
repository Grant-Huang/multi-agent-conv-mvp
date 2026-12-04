//! RT-ASSTSEED（#596 U-01）：助理消息的演示种子只在 `test_fixtures=true` 时存在。
//! 生产模式（false）不得出现「产线联锁」等编造消息；已部署旧库里的 3 条固定种子
//! （asst-msg-1/2/3）及其已读记录在启动时清掉，其他消息保留（用户批准 D1，见 #577 方案）。

use std::sync::Arc;
use std::time::Duration;

use an_runtime::config::AppConfig;
use an_runtime::store::Store;
use an_runtime::Runtime;
use serde_json::Value;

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

/// 取助理消息列表
async fn list(base: &str) -> Value {
    let http = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .build()
        .unwrap();
    let r = http
        .get(format!("{base}/api/desktop/v1/assistant/messages"))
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

/// RT-ASSTSEED-01：生产模式新库——助理消息为空、未读数 0
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rt_asstseed_01_prod_mode_has_no_fake_messages() {
    let base = boot_at(&tmp_db("asst-seed-01"), false).await;
    let v = list(&base).await;
    assert_eq!(v["items"].as_array().unwrap().len(), 0, "{v}");
    assert_eq!(v["unread_count"], 0, "{v}");
}

/// RT-ASSTSEED-02：夹具模式仍有 3 条种子（既有行为），重复启动不重复
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rt_asstseed_02_fixture_mode_keeps_seeds() {
    let db = tmp_db("asst-seed-02");
    for _ in 0..2 {
        let base = boot_at(&db, true).await;
        let v = list(&base).await;
        let ids: Vec<&str> = v["items"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|i| i["id"].as_str())
            .collect();
        assert_eq!(ids, ["asst-msg-1", "asst-msg-2", "asst-msg-3"], "{v}");
    }
}

/// RT-ASSTSEED-03：已部署旧库（夹具启动留下种子 + 已读记录 + 一条非种子消息），
/// 以生产模式重启后：3 条固定种子及其已读记录被清；非种子消息保留。
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rt_asstseed_03_prod_restart_purges_only_fixed_seed_ids() {
    let db = tmp_db("asst-seed-03");
    // 模拟旧部署：夹具模式启动（落种子）
    let _ = boot_at(&db, true).await;
    {
        let conn = rusqlite::Connection::open(&db).unwrap();
        conn.execute_batch(
            "INSERT INTO desktop_assistant_read_ids (user_id, id, updated_at)
               VALUES ('local', 'asst-msg-1', '2026-01-01T00:00:00Z');
             INSERT INTO desktop_assistant_messages (id, kind, title, body)
               VALUES ('real-1', 'ordinary', '真实消息', '非种子，必须保留');",
        )
        .unwrap();
    }
    let base = boot_at(&db, false).await;
    let v = list(&base).await;
    let ids: Vec<&str> = v["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|i| i["id"].as_str())
        .collect();
    assert_eq!(ids, ["real-1"], "只应剩非种子消息: {v}");
    let conn = rusqlite::Connection::open(&db).unwrap();
    let left: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM desktop_assistant_read_ids WHERE id LIKE 'asst-msg-%'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(left, 0, "种子的已读记录也应清掉");
}
