//! RT-PCHAT（#577）：统一提醒管道的投递出口把候选写进助理消息流（私聊），
//! 带专业 Agent 署名与「待核实」标注，幂等，且不产生任何会话消息。

use an_runtime::private_chat::{deliver, Candidate};
use an_runtime::store::Store;

fn tmp_store(tag: &str) -> Store {
    let dir = std::env::temp_dir().join(an_core::new_id(tag));
    std::fs::create_dir_all(&dir).unwrap();
    Store::open(&dir.join("an.db")).unwrap()
}

fn cand(id: &str) -> Candidate {
    Candidate {
        id: id.into(),
        reason: "近 7 天 SMT-03 贴片偏移持续上升".into(),
        title: "工艺 Agent 的一条主动意见".into(),
        agent_id: "process".into(),
        task_id: Some("task-9".into()),
        priority: 2,
        unverified: true,
    }
}

/// RT-PCHAT-01：投递后出现在助理消息流，署名、关联任务、原因齐全，标「待核实」，未读。
#[test]
fn rt_pchat_01_delivered_to_assistant_stream() {
    let store = tmp_store("pchat1");
    assert!(deliver(&store, &cand("c-1")).unwrap(), "首次投递应写入");
    let rows = store.list_desktop_assistant_messages("local").unwrap();
    assert_eq!(rows.len(), 1, "助理消息流应有 1 条");
    let m = &rows[0];
    assert_eq!(m.id, "c-1");
    assert_eq!(m.source, "agent:process", "署名为产生方 agent");
    assert_eq!(m.task_id.as_deref(), Some("task-9"));
    assert!(m.body.contains("贴片偏移"), "正文是原因：{}", m.body);
    assert!(m.title.contains("待核实"), "内省候选标待核实：{}", m.title);
    assert!(!m.read, "新投递的消息未读");
}

/// RT-PCHAT-02：同一 id 重复投递只入库一次；非内省候选不标待核实。
#[test]
fn rt_pchat_02_idempotent_and_no_unverified_mark() {
    let store = tmp_store("pchat2");
    let mut c = cand("c-2");
    c.unverified = false;
    assert!(deliver(&store, &c).unwrap());
    assert!(!deliver(&store, &c).unwrap(), "重复投递返回 false");
    let rows = store.list_desktop_assistant_messages("local").unwrap();
    assert_eq!(rows.len(), 1);
    assert!(!rows[0].title.contains("待核实"), "{}", rows[0].title);
}

/// RT-PCHAT-03：投递不产生任何会话（不插进用户当前会话）。
#[test]
fn rt_pchat_03_does_not_touch_conversations() {
    let store = tmp_store("pchat3");
    let before = store.list_conversations().unwrap().len();
    deliver(&store, &cand("c-3")).unwrap();
    assert_eq!(store.list_conversations().unwrap().len(), before);
}
