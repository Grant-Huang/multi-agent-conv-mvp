//! RT-IDEN-10～14：任务面与事件面按身份过滤（#397 P2/S2b，2026-12-04 用户批准口径）。
//! 用例定义见 docs/testing/cases/。归属规则：任务随会话派生
//! （LEFT JOIN conversations.principal_id；孤儿任务按 local）；
//! 未授权读一律 404 / 不进列表 / 进 aggregate 的 missing（不泄漏存在性与内容）。

use std::sync::Arc;
use std::time::Duration;

use an_core::{
    EventKind, EventPublisher, PolicyVerdict, Role, RouteDecision, TaskClass, TaskEvent,
    TaskRecord, TaskStatus,
};
use an_runtime::config::AppConfig;
use an_runtime::store::Store;
use an_runtime::Runtime;
use serde_json::{json, Value};

async fn serve(app: axum::Router) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    format!("http://{addr}")
}

fn config() -> AppConfig {
    toml::from_str(
        "[llm]\nbase_url = \"http://127.0.0.1:9/v1\"\nmodel = \"m\"\nmax_retries = 0\n\
         [agents.general]\nenabled = false\n[agents.coding]\nenabled = false\n\
         [desktop]\ntest_fixtures = true\n",
    )
    .unwrap()
}

struct Api {
    base: String,
    http: reqwest::Client,
}

impl Api {
    async fn get(&self, path: &str, principal: Option<&str>) -> (u16, Value) {
        let mut r = self.http.get(format!("{}{path}", self.base));
        if let Some(p) = principal {
            r = r.header("x-desktop-principal", p);
        }
        let resp = r.send().await.unwrap();
        (
            resp.status().as_u16(),
            resp.json().await.unwrap_or(Value::Null),
        )
    }

    async fn post(&self, path: &str, principal: Option<&str>) -> (u16, Value) {
        self.post_body(path, principal, json!({})).await
    }

    async fn post_body(&self, path: &str, principal: Option<&str>, body: Value) -> (u16, Value) {
        let mut r = self.http.post(format!("{}{path}", self.base)).json(&body);
        if let Some(p) = principal {
            r = r.header("x-desktop-principal", p);
        }
        let resp = r.send().await.unwrap();
        (
            resp.status().as_u16(),
            resp.json().await.unwrap_or(Value::Null),
        )
    }
}

struct World {
    rt: Arc<Runtime>,
    api: Api,
    conv_alice: String,
    conv_bob: String,
    task_alice: String,
    task_bob: String,
    task_orphan: String,
}

fn sample_task(id: &str, conv: &str, goal: &str) -> TaskRecord {
    TaskRecord {
        id: id.into(),
        conversation_id: conv.into(),
        goal: goal.into(),
        role: Role::General,
        status: TaskStatus::Completed,
        route: RouteDecision {
            preferred_agent: None,
            task_class: TaskClass::L1,
            execution_role: Role::General,
            required_tools: vec![],
            risk_level: an_core::Risk::Low,
            reason: String::new(),
            template_id: String::new(),
            deliverable: String::new(),
            slots_ok: String::new(),
        },
        policy: PolicyVerdict {
            auto_execute: true,
            needs_review: false,
            notes: vec![],
            candidates: vec![],
        },
        result: None,
        review: None,
        assignment: None,
        parent_id: None,
        fanout_kind: None,
        branch_id: None,
        template_id: None,
        created_at: an_core::now(),
        updated_at: an_core::now(),
    }
}

async fn boot() -> World {
    let dir = std::env::temp_dir().join(an_core::new_id("an-taskscope"));
    std::fs::create_dir_all(&dir).unwrap();
    let rt = Arc::new(Runtime::new(config(), Store::open(&dir.join("an.db")).unwrap()).unwrap());
    let conv_alice = rt
        .store
        .create_conversation_for("alice", "alice 的会话")
        .unwrap()
        .id;
    let conv_bob = rt
        .store
        .create_conversation_for("bob", "bob 的会话")
        .unwrap()
        .id;
    let task_alice = "TASK-IDEN-A".to_string();
    let task_bob = "TASK-IDEN-B".to_string();
    let task_orphan = "TASK-IDEN-ORPHAN".to_string();
    rt.store
        .insert_task(
            &sample_task(&task_alice, &conv_alice, "alice 的目标一眼就能认出来"),
            "",
            None,
        )
        .unwrap();
    rt.store
        .insert_task(
            &sample_task(&task_bob, &conv_bob, "bob 专属目标字样"),
            "",
            None,
        )
        .unwrap();
    // 孤儿任务：会话不存在 → 归属按 local（2026-12-04 批准口径）
    rt.store
        .insert_task(
            &sample_task(&task_orphan, "conv-not-exist", "孤儿任务字样"),
            "",
            None,
        )
        .unwrap();
    let api = Api {
        base: serve(an_server::api(rt.clone())).await,
        http: reqwest::Client::builder()
            .timeout(Duration::from_secs(10))
            .build()
            .unwrap(),
    };
    World {
        rt,
        api,
        conv_alice,
        conv_bob,
        task_alice,
        task_bob,
        task_orphan,
    }
}

/// RT-IDEN-10：任务列表按会话归属过滤——alice 只见自己会话的任务；
/// 本机默认身份（local）只加可见孤儿任务；跨会话 conversation_id 过滤对他人会话返回空。
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rt_iden_10_task_list_scoped_by_conversation_owner() {
    let w = boot().await;
    let (s, v) = w.api.get("/api/tasks", Some("alice")).await;
    assert_eq!(s, 200, "{v}");
    let ids: Vec<&str> = v
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|t| t["id"].as_str())
        .collect();
    assert!(
        ids.contains(&w.task_alice.as_str()),
        "alice 应见自己的任务：{ids:?}"
    );
    assert!(
        !ids.contains(&w.task_bob.as_str()),
        "alice 不得见 bob 的任务：{ids:?}"
    );
    assert!(
        !ids.contains(&w.task_orphan.as_str()),
        "孤儿任务按 local，alice 不得见：{ids:?}"
    );

    // 无头（local）：只见孤儿，不见 alice/bob 的
    let (_, v2) = w.api.get("/api/tasks", None).await;
    let ids2: Vec<&str> = v2
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|t| t["id"].as_str())
        .collect();
    assert!(
        ids2.contains(&w.task_orphan.as_str()),
        "local 应见孤儿任务：{ids2:?}"
    );
    assert!(!ids2.contains(&w.task_alice.as_str()) && !ids2.contains(&w.task_bob.as_str()));

    // 带他人会话过滤：alice 查 bob 会话 → 空
    let (_, v3) = w
        .api
        .get(
            &format!("/api/tasks?conversation_id={}", w.conv_bob),
            Some("alice"),
        )
        .await;
    assert!(
        v3.as_array().unwrap().is_empty(),
        "alice 查 bob 会话应为空：{v3}"
    );
}

/// RT-IDEN-11：他人任务详情 404（不泄漏存在性；与任务不存在同形）。
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rt_iden_11_get_task_cross_principal_is_404() {
    let w = boot().await;
    let (s_own, v_own) = w
        .api
        .get(&format!("/api/tasks/{}", w.task_alice), Some("alice"))
        .await;
    assert_eq!(s_own, 200, "{v_own}");
    assert_eq!(v_own["task"]["goal"], "alice 的目标一眼就能认出来");

    let (s_bob, v_bob) = w
        .api
        .get(&format!("/api/tasks/{}", w.task_alice), Some("bob"))
        .await;
    assert_eq!(s_bob, 404, "bob 看他人任务应 404：{v_bob}");
    let (s_ghost, v_ghost) = w.api.get("/api/tasks/TASK-GHOST", Some("bob")).await;
    assert_eq!(s_ghost, 404);
    assert_eq!(
        v_bob["error"], v_ghost["error"],
        "他人任务与不存在任务响应同形（不泄漏）"
    );
    // 孤儿任务：local 可见，alice 不可见
    let (s_orphan_alice, _) = w
        .api
        .get(&format!("/api/tasks/{}", w.task_orphan), Some("alice"))
        .await;
    assert_eq!(s_orphan_alice, 404);
    let (s_orphan_local, _) = w
        .api
        .get(&format!("/api/tasks/{}", w.task_orphan), None)
        .await;
    assert_eq!(s_orphan_local, 200, "孤儿任务 local 应可见");
}

/// RT-IDEN-12：他人任务的动作（cancel/approve/review-verdict）一律 404；本人的不走 404。
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rt_iden_12_task_actions_cross_principal_are_404() {
    let w = boot().await;
    for action in ["cancel", "approve"] {
        let (s, v) = w
            .api
            .post(
                &format!("/api/tasks/{}/{}", w.task_alice, action),
                Some("bob"),
            )
            .await;
        assert_eq!(s, 404, "bob 对 alice 任务 {action} 应 404：{v}");
    }
    let (s_rev, v_rev) = w
        .api
        .post_body(
            &format!("/api/tasks/{}/review-verdict", w.task_alice),
            Some("bob"),
            json!({"verdict": "accept"}),
        )
        .await;
    assert_eq!(
        s_rev, 404,
        "bob 对 alice 任务 review-verdict 应 404：{v_rev}"
    );
    let (s_rev_own, _) = w
        .api
        .post_body(
            &format!("/api/tasks/{}/review-verdict", w.task_alice),
            Some("alice"),
            json!({"verdict": "accept"}),
        )
        .await;
    assert_ne!(s_rev_own, 404, "本人 review-verdict 不应被身份层拒");
    // 本人动作不被身份层拦（动作语义本身由 orchestrator 决定）
    let (s_own, _) = w
        .api
        .post(
            &format!("/api/tasks/{}/cancel", w.task_alice),
            Some("alice"),
        )
        .await;
    assert_ne!(s_own, 404, "本人 cancel 不应被身份层拒");
    let (s_own2, _) = w
        .api
        .post(
            &format!("/api/tasks/{}/approve", w.task_alice),
            Some("alice"),
        )
        .await;
    assert_ne!(s_own2, 404, "本人 approve 不应被身份层拒");
}

/// RT-IDEN-13：聚合投影只投影本人任务；他人任务与不存在任务都进 missing，内容零泄漏。
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rt_iden_13_aggregate_hides_cross_principal_tasks() {
    let w = boot().await;
    let ids = format!("{},{},{}", w.task_alice, w.task_bob, "TASK-GHOST");
    let (s, v) = w
        .api
        .get(
            &format!("/api/desktop/v1/tasks/aggregate?ids={ids}"),
            Some("alice"),
        )
        .await;
    assert_eq!(s, 200, "{v}");
    let items = v["items"].as_array().unwrap();
    assert_eq!(items.len(), 1, "alice 只应投影自己的任务：{items:?}");
    assert_eq!(items[0]["task_id"], w.task_alice.as_str());
    let missing: Vec<&str> = v["missing"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|m| m.as_str())
        .collect();
    assert!(
        missing.contains(&w.task_bob.as_str()),
        "他人任务进 missing：{missing:?}"
    );
    assert!(
        missing.contains(&"TASK-GHOST"),
        "不存在任务进 missing：{missing:?}"
    );
    assert!(
        !v.to_string().contains("bob 专属目标字样"),
        "响应体不得含他人任务内容"
    );
}

/// RT-IDEN-14：事件流按会话归属过滤——bob 订阅 alice 会话收不到该会话事件；alice 能收到。
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rt_iden_14_events_stream_filters_by_conversation_owner() {
    let w = boot().await;
    // bob 订阅 alice 的会话
    let mut bob_stream = w
        .api
        .http
        .get(format!(
            "{}/api/events?conversation_id={}",
            w.api.base, w.conv_alice
        ))
        .header("x-desktop-principal", "bob")
        .send()
        .await
        .unwrap();
    assert_eq!(bob_stream.status(), 200);
    // alice 自己订阅同一会话
    let mut alice_stream = w
        .api
        .http
        .get(format!(
            "{}/api/events?conversation_id={}",
            w.api.base, w.conv_alice
        ))
        .header("x-desktop-principal", "alice")
        .send()
        .await
        .unwrap();

    w.rt.bus.publish(TaskEvent {
        id: "evt-iden-14".into(),
        conversation_id: w.conv_alice.clone(),
        task_id: Some(w.task_alice.clone()),
        kind: EventKind::Progress,
        status: None,
        message: "身份过滤探针".into(),
        stream_id: None,
        created_at: an_core::now(),
    });

    // alice 应收到探针事件
    let mut got_alice = false;
    for _ in 0..10 {
        let chunk = tokio::time::timeout(Duration::from_secs(2), alice_stream.chunk())
            .await
            .expect("alice 等待事件超时")
            .unwrap();
        if let Some(bytes) = chunk {
            if String::from_utf8_lossy(&bytes).contains("evt-iden-14") {
                got_alice = true;
                break;
            }
        }
    }
    assert!(got_alice, "alice 应收到自己会话的事件");

    // bob 在有界窗口内收不到该事件（流保持无该会话内容）
    let mut bob_saw = false;
    for _ in 0..3 {
        match tokio::time::timeout(Duration::from_millis(400), bob_stream.chunk()).await {
            Ok(Ok(Some(bytes))) => {
                if String::from_utf8_lossy(&bytes).contains("evt-iden-14") {
                    bob_saw = true;
                }
            }
            _ => break,
        }
    }
    assert!(!bob_saw, "bob 订阅他人会话不得收到其事件");
}
