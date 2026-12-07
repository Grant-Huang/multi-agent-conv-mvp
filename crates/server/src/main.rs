//! AgentNexus MVP 服务入口。
//!
//! 用法：`cargo run --bin agentnexus -- [配置文件路径]`（默认 `config.toml`）

use std::path::PathBuf;
use std::sync::Arc;

use an_runtime::config::AppConfig;
use an_runtime::store::Store;
use an_runtime::Runtime;
use anyhow::{Context, Result};
use tower_http::services::{ServeDir, ServeFile};
use tower_http::trace::TraceLayer;

#[tokio::main]
async fn main() -> Result<()> {
    // 子命令：`agentnexus reset-access-code [配置文件路径]`（S4a，#742：重置配对码、旧会话全失效）
    let mut cli_args = std::env::args().skip(1);
    let first_arg = cli_args.next();
    if first_arg.as_deref() == Some("reset-access-code") {
        let config_path = PathBuf::from(cli_args.next().unwrap_or_else(|| "config.toml".into()));
        let config = AppConfig::load(&config_path)?;
        let dir = std::path::Path::new(&config.server.db_path)
            .parent()
            .context("server.db_path 没有父目录，无法放置人凭证哈希文件")?;
        let gate = an_server::human_session::HumanGate::open(Some(dir))?;
        gate.reset_code()?;
        let code = gate.take_fresh_code().context("重置后没有生成新配对码")?;
        println!("已重置人凭证。新配对码（仅显示一次）：{code}");
        println!("正在运行的服务里的旧浏览器会话已全部失效；输入新码即可解锁批准操作。");
        return Ok(());
    }
    let config_path = PathBuf::from(first_arg.unwrap_or_else(|| "config.toml".into()));
    let config = AppConfig::load(&config_path)?;
    // 桌面模式校验（#813；CH-P3）：非 mom 即启动失败并列出合法取值，不静默回退。
    config.desktop.validate().map_err(|e| anyhow::anyhow!(e))?;

    // 日志：控制台 + JSON 文件（埋点，给自动排查用）+ 最近问题缓冲（/api/diagnostics）
    let log_dir = (!config.logging.dir.is_empty()).then(|| PathBuf::from(&config.logging.dir));
    let (diagnostics, _log_guard) = an_observe::init(
        "agentnexus",
        &an_observe::LogConfig {
            dir: log_dir.clone(),
            level: config.logging.level.clone(),
        },
    );

    let store = Store::open(&config.server.db_path)?;
    // #431：库由更新版本的 AgentNexus 写入时，明确告知新表数据在本程序不可读写
    if let Some(v) = store.newer_schema_version() {
        tracing::warn!(
            event = "store.newer_schema",
            lib_version = v,
            binary_version = an_runtime::store::SCHEMA_VERSION,
            "数据库由更新版本的 AgentDeck 写入：个人记忆等新表数据在本程序不可读写"
        );
        println!(
            "⚠️ 数据库由更新版本的 AgentDeck 写入（库 schema v{v} > 本程序 v{}）：个人记忆等新数据在本程序不可读写；请使用写入该库的版本，或恢复升级前的备份。",
            an_runtime::store::SCHEMA_VERSION
        );
    }
    let rt = Arc::new(Runtime::with_mcp_diagnostics(config.clone(), store, diagnostics).await?);
    rt.start_background();

    // 启动时检查一次 LLM 连通性（失败不退出，方便先启动服务再开模型）
    match rt.llm.list_models().await {
        Ok(models) => {
            tracing::info!(event = "llm.connected", base_url = %config.llm.base_url, ?models, "LLM 已连接")
        }
        Err(e) => {
            tracing::warn!(event = "llm.unreachable", code = an_core::codes::LLM_UNREACHABLE, base_url = %config.llm.base_url, error = %format!("{e:#}"), "暂时无法连接 LLM")
        }
    }
    for card in rt.registry.cards() {
        tracing::info!(
            event = "agent.registered",
            "Agent [{:<8}] {}（{}，{}）{}",
            card.role.as_str(),
            card.name,
            card.id,
            card.kind,
            if card.enabled {
                "可用".to_string()
            } else {
                format!("不可用：{}", card.disabled_reason.unwrap_or_default())
            }
        );
    }

    let (mut app, gate) = an_server::api_with_gate(rt.clone());
    // S4a（#742）：首启 / 重置生成的配对码只在控制台显示一次；不经 tracing、不进日志文件
    if let Some(code) = gate.take_fresh_code() {
        println!("──────────────────────────────────────────────");
        println!(" 人凭证配对码（仅显示一次）：{code}");
        println!(" 在浏览器输入此码解锁批准操作（无效码请用重置命令）：");
        println!("   agentnexus reset-access-code");
        println!("──────────────────────────────────────────────");
    }
    // Fixture identities must never become public production authorization.
    let mut mom_clock = None;
    let mut ops_publisher = None;
    if config
        .server
        .bind
        .parse::<std::net::SocketAddr>()
        .is_ok_and(|a| a.ip().is_loopback())
    {
        let db = std::path::Path::new(&config.server.db_path).with_extension("mom.db");
        let engine = Arc::new(std::sync::Mutex::new(an_runtime::mom::Engine::open(db)?));
        let mut state = an_server::mom::AppState::scripted(engine.clone());
        // T-50：可选 `DesConnector`（config `[mom] des_mcp` 或 `AN_MOM_DES_MCP`）；与 MOM / World Adapter 共用同一 Engine
        let des_cmd = {
            let from_cfg = config.mom.des_mcp.trim();
            if !from_cfg.is_empty() {
                Some(from_cfg.to_string())
            } else {
                std::env::var("AN_MOM_DES_MCP")
                    .ok()
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
            }
        };
        let des_connector = if let Some(command) = des_cmd {
            let admin_token = an_core::new_id("des-admin");
            let connector = an_server::mom_des_connector::DesConnector::spawn(
                std::path::Path::new(&command),
                &[],
                &admin_token,
            )
            .await
            .with_context(|| {
                format!(
                    "simulated factory (des_mcp={command}) failed to start; set empty des_mcp to skip"
                )
            })?;
            let connector = Arc::new(connector);
            state = state.with_des(connector.clone());
            tracing::info!(
                event = "des.connected",
                command = %command,
                "Simulated factory connected over MCP stdio (assumed parameters; not a real plant)"
            );
            Some(connector)
        } else {
            None
        };
        mom_clock = Some(an_server::mom::spawn_clock(state.clone()));
        // 运营频道（[mom] chat_bridge，默认关闭）：发布器消费 MOM 发件箱，案例卡进固定会话 ops-channel
        if config.mom.chat_bridge_effective(&config.desktop.mode) {
            let ops_db = std::path::Path::new(&config.server.db_path).with_extension("ops.db");
            let publisher = Arc::new(std::sync::Mutex::new(
                an_runtime::mom::ops_desk::OpsPublisher::open(
                    &ops_db,
                    rt.store.clone(),
                    an_runtime::mom::ops_desk::OpsConfig {
                        merge_secs: config.mom.ops_merge_secs,
                        hourly_cap: config.mom.ops_hourly_cap,
                    },
                )?,
            ));
            ops_publisher = Some(an_server::mom_ops::spawn_publisher(
                state.engine.clone(),
                publisher.clone(),
            ));
            app = app.merge(an_server::mom_ops::router(an_server::mom_ops::OpsState {
                engine: state.engine.clone(),
                publisher,
            }));
        }
        // World Adapter M0 Mock（协议五操作 + 实验控制 + 运营频道投影）；故障注入关闭
        if config.mom.world_mock_effective(&config.desktop.mode) {
            app = app.merge(an_server::mom_world_mock::router(
                an_server::mom_world_mock::WorldMockState::with_app_store(false, rt.store.clone()),
            ));
            // M1/T-50：远程 DES 读适配；有 des_mcp 时走真连接器，否则保持内存桩（回归）
            let world_des = match &des_connector {
                Some(connector) => an_server::mom_world_des::WorldDesState::with_connector(
                    connector.clone(),
                    engine.clone(),
                    Some(rt.store.clone()),
                ),
                None => {
                    an_server::mom_world_des::WorldDesState::with_app_store(true, rt.store.clone())
                }
            };
            app = app.merge(an_server::mom_world_des::router(world_des));
            // M3：生产只读 stub（权威源登记；无真实凭据/egress）
            // world_mock 演示门控下开启测试控件（与 DES 内存桩一致）；真站点路径另案。
            app = app.merge(an_server::mom_world_prod::router(
                an_server::mom_world_prod::WorldProdState::with_test_controls(),
            ));
            // 连接器描述符与健康探测（契约 K4/K6，docs/contracts/connector.md；#488）
            app = app.merge(an_server::mom_world_descriptors::router());
            // S1-a（#684）：MOM-MCP Mock MES 模拟世界（des_dynamic）；配置 `[mom] mcpmes_mcp` 才挂
            let mcpmes_cmd = config.mom.mcpmes_mcp.trim().to_string();
            // D-163（#792）：世界目录聚合各后端绑定登记；切片一接 mcpmes
            let mut world_directory = an_server::mom_world_directory::WorldDirectory::default();
            // #813/D-169：mock 后端挂载即登记一个模拟世界（默认模式的世界列表口径；
            // 世界标注 simulated，CH-P8）。
            if config.mom.world_mock_effective(&config.desktop.mode) {
                world_directory.add_static_entry(serde_json::json!({
                    "world_id": "mock",
                    "label": "Mock 模拟车间",
                    "backend": "mock",
                    "provenance": "simulated",
                    "access_mode": "writable",
                    "factory_model": serde_json::Value::Null,
                    "run": serde_json::Value::Null,
                }));
            }
            if !mcpmes_cmd.is_empty() {
                let mcpmes_state = an_server::mom_world_mcpmes::WorldMcpMesState::with_config(
                    mcpmes_cmd,
                    config.mom.mcpmes_db.trim().to_string(),
                )
                // P3：受信 Execute 写回 MOM 动作账本需要引擎句柄
                .with_engine(state.engine.clone());
                world_directory.set_mcpmes(mcpmes_state.clone());
                app = app.merge(an_server::mom_world_mcpmes::router(mcpmes_state));
            }
            app = app.merge(an_server::mom_world_directory::router(world_directory));
        }
        // #813（宪章 v1.12 第 3 节第 2 条）：MOM 没有自己的产品界面——/mom/ 页面与
        // /mom 旧路由下线，/api/mom/* 接口原样根挂载；an-mom 测试二进制不受影响。
        app = app
            .merge(an_server::mom::api_router(state))
            .route(
                "/mom/",
                axum::routing::get(|| async {
                    (
                        axum::http::StatusCode::NOT_FOUND,
                        "MOM 页面已下线：桌面入口见根路径；/api/mom/* 接口照旧。",
                    )
                }),
            )
            .route(
                "/mom/{*rest}",
                axum::routing::get(|| async {
                    (
                        axum::http::StatusCode::NOT_FOUND,
                        "MOM 页面已下线：桌面入口见根路径；/api/mom/* 接口照旧。",
                    )
                }),
            );
    } else {
        // Explain the unavailable entry instead of falling back to the chat SPA.
        app = app.route(
            "/mom/",
            axum::routing::get(|| async {
                (
                    axum::http::StatusCode::FORBIDDEN,
                    "MOM 模拟审批仅在 loopback 监听下启用；企业身份与权限尚未接入。",
                )
            }),
        );
    }
    // 如果前端已经构建（web/dist），一并提供静态页面
    let static_dir = &config.server.static_dir;
    if static_dir.join("index.html").exists() {
        let index = ServeFile::new(static_dir.join("index.html"));
        app = app.fallback_service(ServeDir::new(static_dir).not_found_service(index));
        tracing::info!("前端页面：http://{}", config.server.bind);
    } else {
        tracing::info!(
            "未找到 {}/index.html，只提供 API（开发时请用 `npm run dev`）",
            static_dir.display()
        );
    }

    // S4a（#742）：MOM / World Adapter 路由在 api() 之外合并到 app，外层再上一道人凭证闸
    //（与 api() 内同一门实例、同一规则，重复检查幂等）。
    app = app
        .layer(axum::middleware::from_fn(
            an_server::human_session::gate_layer,
        ))
        .layer(axum::Extension(gate.clone()));

    let listener = tokio::net::TcpListener::bind(&config.server.bind)
        .await
        .with_context(|| format!("无法监听 {}", config.server.bind))?;
    for role in an_core::Role::ALL {
        if let Ok(ids) = rt.registry.group_ids(role) {
            tracing::info!(event = "pool.resolved", role = role.as_str(), members = ?ids, "执行组");
        }
    }
    tracing::info!(event = "server.started", bind = %config.server.bind, "AgentDeck 已启动：http://{}", config.server.bind);
    let app = an_server::host_guard::protect(
        app.layer(TraceLayer::new_for_http()),
        listener.local_addr()?.port(),
    );
    axum::serve(listener, app).await?;
    if let Some(clock) = mom_clock {
        clock.abort();
    }
    if let Some(ops) = ops_publisher {
        ops.abort();
    }
    Ok(())
}
