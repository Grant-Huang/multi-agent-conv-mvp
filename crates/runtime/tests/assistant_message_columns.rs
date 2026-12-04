//! RT-ASSTMSG（#577 第三个 PR）：助理消息表补 source / created_at / task_id 三列，
//! 并提供幂等写入方法（同一 id 只入库一次）。本 PR 不接任何生产方。

use an_runtime::store::Store;

fn tmp_db(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(an_core::new_id(tag));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join("an.db")
}

/// RT-ASSTMSG-01：旧库（只有 id/kind/title/body 四列）可重复打开并补列，旧行保留，
/// 新列取默认值；已读投影不受影响。
#[test]
fn rt_asstmsg_01_old_four_column_table_migrates() {
    let path = tmp_db("asstmsg-migrate");
    {
        let conn = rusqlite::Connection::open(&path).unwrap();
        conn.execute_batch(
            "CREATE TABLE desktop_assistant_messages (
                id TEXT PRIMARY KEY, kind TEXT NOT NULL, title TEXT NOT NULL, body TEXT NOT NULL);
             INSERT INTO desktop_assistant_messages VALUES ('old-1','ordinary','旧消息','旧正文');
             CREATE TABLE desktop_assistant_read_ids (
                user_id TEXT NOT NULL DEFAULT '', id TEXT NOT NULL,
                updated_at TEXT NOT NULL DEFAULT '', PRIMARY KEY (user_id, id));
             INSERT INTO desktop_assistant_read_ids VALUES ('local','old-1','2026-01-01T00:00:00Z');",
        )
        .unwrap();
    }
    for _ in 0..2 {
        let store = Store::open(&path).expect("旧库应能打开（可重复打开）");
        let rows = store.list_desktop_assistant_messages("local").unwrap();
        assert_eq!(rows.len(), 1);
        let m = &rows[0];
        assert_eq!((m.id.as_str(), m.title.as_str()), ("old-1", "旧消息"));
        assert!(m.read, "已读态应保留");
        assert_eq!(m.source, "", "旧行 source 取默认空串");
        assert_eq!(m.created_at, "", "旧行 created_at 取默认空串");
        assert_eq!(m.task_id, None, "旧行 task_id 为 NULL");
    }
}

/// RT-ASSTMSG-02：幂等写入——同一 id 写两次只有一行，第二次返回 false；字段落库。
#[test]
fn rt_asstmsg_02_insert_is_idempotent() {
    let store = Store::open(&tmp_db("asstmsg-idem")).unwrap();
    let first = store
        .insert_desktop_assistant_message(
            "m-1",
            "ordinary",
            "标题",
            "正文",
            "agent:test",
            Some("task-1"),
        )
        .unwrap();
    let second = store
        .insert_desktop_assistant_message(
            "m-1",
            "ordinary",
            "改过的标题",
            "改过的正文",
            "agent:test",
            Some("task-1"),
        )
        .unwrap();
    assert!(first && !second, "首次写入 true，重复写入 false");
    let rows = store.list_desktop_assistant_messages("local").unwrap();
    assert_eq!(rows.len(), 1, "重复写入不得产生第二行");
    let m = &rows[0];
    assert_eq!(m.title, "标题", "重复写入不覆盖已有内容");
    assert_eq!(m.source, "agent:test");
    assert_eq!(m.task_id.as_deref(), Some("task-1"));
    assert!(!m.created_at.is_empty(), "created_at 由服务端生成");
    assert!(!m.read, "新消息默认未读");
}

/// RT-ASSTMSG-03：列表按 created_at 倒序（新的在前），已读按用户隔离不变。
#[test]
fn rt_asstmsg_03_sorted_newest_first_and_read_unchanged() {
    let path = tmp_db("asstmsg-order");
    let store = Store::open(&path).unwrap();
    store
        .insert_desktop_assistant_message("a", "ordinary", "先", "x", "s", None)
        .unwrap();
    // created_at 精度为秒级时保证先后：显式回填较早时间
    {
        let conn = rusqlite::Connection::open(&path).unwrap();
        conn.execute(
            "UPDATE desktop_assistant_messages SET created_at='2026-01-01T00:00:00Z' WHERE id='a'",
            [],
        )
        .unwrap();
    }
    store
        .insert_desktop_assistant_message("b", "ordinary", "后", "x", "s", None)
        .unwrap();
    store
        .mark_desktop_assistant_reads("local", &["a".to_string()])
        .unwrap();
    let rows = store.list_desktop_assistant_messages("local").unwrap();
    let ids: Vec<&str> = rows.iter().map(|m| m.id.as_str()).collect();
    assert_eq!(ids, ["b", "a"], "新的在前");
    assert!(rows.iter().find(|m| m.id == "a").unwrap().read);
    assert!(!rows.iter().find(|m| m.id == "b").unwrap().read);
    let other = store.list_desktop_assistant_messages("alice").unwrap();
    assert!(other.iter().all(|m| !m.read), "已读按用户隔离");
}
