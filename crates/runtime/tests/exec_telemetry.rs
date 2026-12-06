//! RT-EXECMAT-04（#511 / R-20261127-M8）：执行资料注入埋点与事实一致。
//!
//! 委派处（conversation.rs）只对「永远不会有注入」的结局发 `session.materials.exec`
//! （switch_off / empty / role_skipped）；实际注入/扣留在 orchestrator `run_on_group`
//! 按执行者类型决定并发同事件（带 task_id、agent_kind）：本机 general 注入报
//! `exec_injected=true, reason=injected`；外部 A2A 扣留报 `exec_injected=false,
//! reason=external_withheld`；coding 无资料则无注入事件。日志与请求是否带资料块
//! 逐一对账——#407 后委派处按角色推断的埋点曾与本机 coding / A2A general 的事实相反。
//! 独立测试二进制以获得专属 tracing 订阅器（set_global_default 每进程一次）。

use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use an_agents::a2a::{A2aHttpAgent, A2aSpec};
use an_core::{
    AgentAdapter, AgentCard, EventSink, PolicyVerdict, Risk, Role, RouteDecision, TaskClass,
    TaskResult, TaskSpec, TaskStatus, WorkerStatus,
};
use an_llm::{LlmClient, LlmConfig};
use an_runtime::bus::Bus;
use an_runtime::composer::Composer;
use an_runtime::orchestrator::Orchestrator;
use an_runtime::registry::AgentRegistry;
use an_runtime::store::Store;
use axum::routing::post;
use axum::{Json, Router};
use serde_json::{json, Value};

/// 记录收到的 TaskSpec 的本机假 agent（kind != "a2a" 即本机执行者）
struct Spy {
    card: AgentCard,
    seen: Arc<Mutex<Option<TaskSpec>>>,
}

#[async_trait::async_trait]
impl AgentAdapter for Spy {
    fn card(&self) -> &AgentCard {
        &self.card
    }
    async fn run(&self, spec: TaskSpec, _: EventSink) -> anyhow::Result<TaskResult> {
        *self.seen.lock().unwrap() = Some(spec);
        Ok(TaskResult {
            status: WorkerStatus::Succeeded,
            summary: "本机做完了".into(),
            artifacts: vec![],
            evidence: vec![],
            errors: vec![],
        })
    }
}

fn spy(id: &str, role: Role, kind: &str, seen: Arc<Mutex<Option<TaskSpec>>>) -> Arc<Spy> {
    Arc::new(Spy {
        card: AgentCard {
            id: id.into(),
            kind: kind.into(),
            agent_type: "general".into(),
            location: "本机".into(),
            max_concurrent: 1,
            role,
            name: id.into(),
            description: String::new(),
            tools: vec![],
            enabled: true,
            disabled_reason: None,
        },
        seen,
    })
}

/// 记录请求体的假外部 agent 服务
async fn serve_capture(seen: Arc<Mutex<Vec<Value>>>) -> String {
    let s = seen.clone();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let app = Router::new().route(
        "/run",
        post(move |Json(req): Json<Value>| {
            s.lock().unwrap().push(req);
            async { Json(json!({"status": "succeeded", "summary": "外部做完"})) }
        }),
    );
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    format!("http://{addr}")
}

fn env(
    assign: BTreeMap<String, Vec<String>>,
    agents: Vec<Arc<dyn AgentAdapter>>,
) -> (Arc<Store>, Arc<Orchestrator>) {
    let store = Arc::new(Store::open(Path::new(":memory:")).unwrap());
    let bus = Arc::new(Bus::new(store.clone()));
    let registry = AgentRegistry::new(assign);
    for a in agents {
        registry.register(a);
    }
    // 端口 1 不可连接：交付消息退回模板，不依赖真实模型
    let llm = LlmClient::new(LlmConfig {
        base_url: "http://127.0.0.1:1/v1".into(),
        model: "none".into(),
        max_retries: 0,
        decision_max_tokens: None,
        generation_timeout_secs: None,
        ..Default::default()
    })
    .unwrap();
    let orch = Arc::new(Orchestrator::new(
        store.clone(),
        bus,
        registry,
        None,
        Composer::new(llm),
        0,
        Duration::from_secs(10),
        Arc::new(an_runtime::template::TemplateRegistry::default()),
    ));
    (store, orch)
}

fn route(role: Role) -> RouteDecision {
    RouteDecision {
        preferred_agent: None,
        task_class: TaskClass::L1,
        execution_role: role,
        required_tools: vec![],
        risk_level: Risk::Low,
        reason: String::new(),
        template_id: String::new(),
        deliverable: String::new(),
        slots_ok: String::new(),
    }
}

fn auto() -> PolicyVerdict {
    PolicyVerdict {
        auto_execute: true,
        needs_review: false,
        notes: vec![],
        candidates: vec![],
    }
}

fn material() -> &'static str {
    "个人记忆「门禁码」：MATERIAL-511（#511 测试假数据）"
}

fn wait_terminal(store: &Store, id: &str) -> TaskStatus {
    for _ in 0..150 {
        if let Ok(Some(t)) = store.get_task(id) {
            if matches!(
                t.status,
                TaskStatus::Completed | TaskStatus::Failed | TaskStatus::Cancelled
            ) {
                return t.status;
            }
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("任务 150 轮内未到终态：{id}");
}

struct Capture(Arc<Mutex<Vec<String>>>);

impl Write for Capture {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0
            .lock()
            .unwrap()
            .push(String::from_utf8_lossy(buf).to_string());
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// 场景切片：取自 start 起 capture 的新增行，拼接成对账窗口
fn window(lines: &Arc<Mutex<Vec<String>>>, start: usize) -> String {
    lines.lock().unwrap()[start..].join("")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rt_execmat_04_exec_telemetry_matches_requests() {
    let lines: Arc<Mutex<Vec<String>>> = Arc::default();
    let subscriber = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .with_ansi(false)
        .with_writer({
            let lines = lines.clone();
            move || Capture(lines.clone())
        })
        .finish();
    tracing::subscriber::set_global_default(subscriber).unwrap();

    // ── 场景 A：coding 角色 + 无资料（委派处闸门后的正确提交形态）→ 无注入事件
    let seen_a: Arc<Mutex<Option<TaskSpec>>> = Arc::default();
    let mut assign = BTreeMap::new();
    assign.insert("coding".into(), vec!["spy-coding".into()]);
    let (store_a, orch_a) = env(
        assign,
        vec![spy("spy-coding", Role::Coding, "builtin", seen_a.clone())],
    );
    let mark = lines.lock().unwrap().len();
    let ta = orch_a
        .submit(
            "c1",
            "改产线脚本",
            "近期摘录",
            route(Role::Coding),
            auto(),
            None,
        )
        .unwrap();
    assert_eq!(wait_terminal(&store_a, &ta.id), TaskStatus::Completed);
    assert!(
        seen_a
            .lock()
            .unwrap()
            .clone()
            .expect("coding 应收到 spec")
            .context
            == "近期摘录",
        "coding 无资料时 context 本体不变"
    );
    let blob_a = window(&lines, mark);
    assert!(
        !blob_a.contains("session.materials.exec"),
        "coding 无资料任务不得产生注入事件（无中生有的埋点同样失真）：{blob_a}"
    );

    // ── 场景 B：A2A general + 资料块 → 请求不含块；日志报 external_withheld
    let seen_b: Arc<Mutex<Vec<Value>>> = Arc::default();
    let endpoint = serve_capture(seen_b.clone()).await;
    let ext = Arc::new(
        A2aHttpAgent::new(A2aSpec {
            id: "ext".into(),
            name: "外部 general".into(),
            role: Role::General,
            agent_type: "ext".into(),
            endpoint,
            max_concurrent: 1,
            timeout: Duration::from_secs(3),
        })
        .unwrap(),
    );
    let mut assign = BTreeMap::new();
    assign.insert("general".into(), vec!["ext".into()]);
    let (store_b, orch_b) = env(assign, vec![ext]);
    let mark = lines.lock().unwrap().len();
    let tb = orch_b
        .submit(
            "c2",
            "整理产线数据",
            "近期摘录",
            route(Role::General),
            auto(),
            Some(material()),
        )
        .unwrap();
    assert_eq!(wait_terminal(&store_b, &tb.id), TaskStatus::Completed);
    let reqs = seen_b.lock().unwrap();
    assert_eq!(reqs.len(), 1, "外部 agent 应恰好收到一次请求");
    assert!(
        !reqs[0]["context"]
            .as_str()
            .unwrap()
            .contains("MATERIAL-511"),
        "外部请求 context 不得含资料块：{}",
        reqs[0]["context"]
    );
    let blob_b = window(&lines, mark);
    assert!(
        blob_b.contains("session.materials.exec")
            && blob_b.contains(&tb.id)
            && blob_b.contains("exec_injected=false")
            && blob_b.contains("external_withheld")
            && blob_b.contains(&format!("agent_kind={}", an_agents::a2a::KIND)),
        "A2A 扣留应发 exec_injected=false / external_withheld / agent_kind=a2a（含 task_id）：{blob_b}"
    );
    assert!(
        !blob_b.contains("exec_injected=true"),
        "A2A 请求未带资料块，日志不得报已注入（M8 修复点）：{blob_b}"
    );
    assert!(
        !blob_b.contains("MATERIAL-511"),
        "埋点不得含资料正文：{blob_b}"
    );
    // 资料块仍持久化（#360 口径不变：本机审计可查）
    assert_eq!(
        store_b.get_task_exec_material(&tb.id).unwrap().as_deref(),
        Some(material())
    );

    // ── 场景 C：本机 general + 资料块 → context 含块；日志报 injected
    let seen_c: Arc<Mutex<Option<TaskSpec>>> = Arc::default();
    let mut assign = BTreeMap::new();
    assign.insert("general".into(), vec!["spy-gen".into()]);
    let (store_c, orch_c) = env(
        assign,
        vec![spy("spy-gen", Role::General, "builtin", seen_c.clone())],
    );
    let mark = lines.lock().unwrap().len();
    let tc = orch_c
        .submit(
            "c3",
            "整理产线数据",
            "近期摘录",
            route(Role::General),
            auto(),
            Some(material()),
        )
        .unwrap();
    assert_eq!(wait_terminal(&store_c, &tc.id), TaskStatus::Completed);
    let spec = seen_c
        .lock()
        .unwrap()
        .clone()
        .expect("本机执行者应收到 spec");
    assert_eq!(
        spec.context,
        format!("近期摘录\n\n{}", material()),
        "本机 general 注入事实不变"
    );
    let blob_c = window(&lines, mark);
    assert!(
        blob_c.contains("session.materials.exec")
            && blob_c.contains(&tc.id)
            && blob_c.contains("exec_injected=true")
            && blob_c.contains(r#"reason="injected""#)
            && blob_c.contains("agent_kind=builtin"),
        "本机注入应发 exec_injected=true / injected / agent_kind=builtin（含 task_id）：{blob_c}"
    );
    assert!(
        !blob_c.contains("MATERIAL-511"),
        "埋点不得含资料正文：{blob_c}"
    );
}
