//! 配置文件（config.toml）结构。所有字段都有默认值，最小配置只需要 `[llm]`。

use std::path::{Path, PathBuf};

use std::collections::BTreeMap;

use an_agents::{AcpConfig, CodingConfig};
use an_core::Risk;
use an_llm::{BackendConfig, LlmConfig};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    #[serde(default)]
    pub server: ServerConfig,
    pub llm: LlmConfig,
    /// 按角色覆盖模型名（例如 Router 用更小更快的模型）
    #[serde(default)]
    pub models: ModelOverrides,
    /// 后端（推理服务 + 限流方式），名字自取；不写时用 `[llm]` 合成一个名为 `default` 的后端
    #[serde(default)]
    pub backends: BTreeMap<String, BackendConfig>,
    /// 角色 → 后端名；没写的角色用 `default` 后端（只有一个后端时用它）
    #[serde(default)]
    pub routing: RoutingConfig,
    #[serde(default)]
    pub agents: AgentsConfig,
    #[serde(default)]
    pub orchestrator: OrchestratorConfig,
    /// 通过 ACP 接入的外部 agent
    #[serde(default)]
    pub acp: AcpSection,
    /// 局域网节点
    #[serde(default)]
    pub nodes: NodesSection,
    #[serde(default)]
    pub logging: LoggingSection,
    #[serde(default)]
    pub conversation: ConversationSection,
    /// Explicitly configured MCP servers; discovery occurs before Runtime assembly.
    #[serde(default)]
    pub mcp: McpSection,
    /// agent 准入与持续信任（E3）；默认关闭，关闭时行为与以前完全相同
    #[serde(default)]
    pub admission: AdmissionSection,
    /// 外发检查（dlp-egress）；默认 off，关闭时行为与以前完全相同
    #[serde(default)]
    pub egress: an_agents::egress::EgressConfig,
    /// MOM 与会话的桥（运营桌面、运营频道）；默认关闭
    #[serde(default)]
    pub mom: MomSection,
    /// 业务内省；默认关闭，关闭时行为与以前完全相同
    #[serde(default)]
    pub introspection: IntrospectionSection,
    /// 桌面壳相关开关（T-95/FIX-C：测试夹具门控）
    #[serde(default)]
    pub desktop: DesktopSection,
}

/// `[desktop]`：桌面壳相关开关。`test_fixtures` 控制 Resume 测试夹具接口（`/resume/fixture/*`）是否挂载；
/// 默认 false（生产缺省不挂载），测试/演示环境显式打开（H4：夹具接口不得在生产可达）。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct DesktopSection {
    /// 桌面模式（D-169/#813）：`mom`（缺省，制造运营桌面）或 `dev_pipeline`（本期未实现）。
    /// 其他取值在启动时失败并列出合法取值（CH-P3，DESIGN 0.7.5）。
    #[serde(default = "default_desktop_mode")]
    pub mode: String,
    pub test_fixtures: bool,
    /// S4a（#742）：人凭证门额外允许的 Origin（host[:port]，开发模式 vite 代理等）；
    /// 空 = 仅同源（Origin host 与请求 Host 一致）
    pub human_credential_allowed_origins: Vec<String>,
}

/// `[mom]`：运营频道和运营桌面（DECISIONS 第 56–58 条）。`chat_bridge` 默认关闭，关闭时行为与以前完全相同。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct MomSection {
    /// 运营频道开关（#813）：字段名/对外类型不变；不写时随桌面模式取缺省
    /// （mode=mom → 开），显式 false 仍可关闭（生产部署）。内部 Option 承载"未写"。
    pub chat_bridge: Option<bool>,
    /// 同一案例的卡片更新合并窗口（秒）
    pub ops_merge_secs: u64,
    /// 运营频道每小时最多新发几张卡，超出的并入汇总卡
    pub ops_hourly_cap: u32,
    /// World Adapter M0 协议/实验 Mock（`/api/world/mock`）。不写时随桌面模式取缺省
    /// （mode=mom → 开，制造运营桌面默认带模拟世界）；显式 false 关闭（生产部署）。
    pub world_mock: Option<bool>,
    /// 模拟工厂命令（`an-des-mcp`）。空 = 不挂 `DesConnector`；非空则主应用 MOM `with_des`（亦可读环境变量 `AN_MOM_DES_MCP`）。
    pub des_mcp: String,
    /// MOM-MCP Mock MES 接入（S1-a，#684）：`mom-mcp` stdio 命令路径。空 = 不挂 mcpmes 世界；
    /// 非空则主应用挂 `/api/world/mcpmes`（模式 `des_dynamic`，MOM_MCP_ALIGNMENT §4.1）。
    pub mcpmes_mcp: String,
    /// MOM-MCP 运行库（SQLite）路径（S1-a/P2，#684）：读端以 `stdio --db <path> --world-read-only`
    /// 打开；空 = 世界可绑定但 Observe 报告世界不可用（不拉起来源进程）。
    pub mcpmes_db: String,
}
pub fn default_desktop_mode() -> String {
    "mom".to_string()
}

/// 桌面模式合法取值（启动校验失败时列出的口径，#813）。
pub const DESKTOP_MODES: &str = "mom（缺省，制造运营桌面）、dev_pipeline（本期未实现）";

impl Default for DesktopSection {
    fn default() -> Self {
        Self {
            mode: default_desktop_mode(),
            test_fixtures: false,
            human_credential_allowed_origins: Vec::new(),
        }
    }
}

impl DesktopSection {
    /// 启动校验（#813；CH-P3）：仅支持 `mom`；其余取值（含 dev_pipeline，本期未实现）
    /// 返回错误并列出合法取值，不静默回退。
    pub fn validate(&self) -> Result<(), String> {
        if self.mode == "mom" {
            Ok(())
        } else {
            Err(format!(
                "[desktop] mode = \"{}\" 不支持；合法取值：{}",
                self.mode, DESKTOP_MODES
            ))
        }
    }
}

impl MomSection {
    /// 运营频道生效值：显式设置优先，未写随桌面模式（mode=mom → 开，其余关）。
    pub fn chat_bridge_effective(&self, mode: &str) -> bool {
        self.chat_bridge.unwrap_or(mode == "mom")
    }

    /// 模拟世界生效值：显式设置优先，未写随桌面模式。
    pub fn world_mock_effective(&self, mode: &str) -> bool {
        self.world_mock.unwrap_or(mode == "mom")
    }
}

impl Default for MomSection {
    fn default() -> Self {
        Self {
            chat_bridge: None,
            ops_merge_secs: 60,
            ops_hourly_cap: 10,
            world_mock: None,
            des_mcp: String::new(),
            mcpmes_mcp: String::new(),
            mcpmes_db: String::new(),
        }
    }
}

/// `[introspection]`：业务内省定时分析与发送闸门。默认关闭。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct IntrospectionSection {
    pub enabled: bool,
    pub schedule_hours: u64,
    pub timeout_secs: u64,
    pub min_samples: u32,
    pub push_threshold: f64,
    pub daily_cap: u32,
    /// 预留，暂不生效（决策第 53 条）
    pub operator_role: String,
    /// 模型解释层（S7）：默认关闭；开启后用后台槽位，取不到则跳过（不排队）
    pub model_explain: bool,
}

impl Default for IntrospectionSection {
    fn default() -> Self {
        Self {
            enabled: false,
            schedule_hours: 24,
            timeout_secs: 120,
            min_samples: 10,
            push_threshold: 4.0,
            daily_cap: 1,
            operator_role: String::new(),
            model_explain: false,
        }
    }
}

/// `[admission]`：外部 agent 的准入规则。默认值取自论文 §5.2。
/// 配置文件里写的 agent（内置、Codex、ACP、已配对节点）视为运维已信任，不走协议。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AdmissionSection {
    pub enabled: bool,
    /// 打分权重：完整度 / 对话质量 / 能力测试
    pub weights: crate::admission::Weights,
    /// 总分达到此值推荐 Member
    pub member_score: f64,
    /// 总分达到此值推荐 Trusted
    pub trusted_score: f64,
    /// 试用期抽检比例（0–1）
    pub sample_rate: f64,
    /// 连续几次不合格记一次警告
    pub failures_per_warning: u32,
    /// 累计几次警告降为 Guest
    pub warnings_to_downgrade: u32,
    /// Member 是否也必须人工审批（Trusted 总是必须）
    pub member_requires_approval: bool,
    /// 抽检种子
    pub seed: u64,
}

impl Default for AdmissionSection {
    fn default() -> Self {
        let d = crate::admission::AdmissionConfig::default();
        Self {
            enabled: false,
            weights: d.weights,
            member_score: d.member_score,
            trusted_score: d.trusted_score,
            sample_rate: d.sample_rate,
            failures_per_warning: d.failures_per_warning,
            warnings_to_downgrade: d.warnings_to_downgrade,
            member_requires_approval: d.member_requires_approval,
            seed: d.seed,
        }
    }
}

impl AdmissionSection {
    /// 转成账本使用的规则（校验在打开账本时进行）
    pub fn rules(&self) -> crate::admission::AdmissionConfig {
        crate::admission::AdmissionConfig {
            weights: self.weights,
            member_score: self.member_score,
            trusted_score: self.trusted_score,
            sample_rate: self.sample_rate,
            failures_per_warning: self.failures_per_warning,
            warnings_to_downgrade: self.warnings_to_downgrade,
            member_requires_approval: self.member_requires_approval,
            seed: self.seed,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct McpSection {
    #[serde(default)]
    pub servers: Vec<an_agents::mcp::McpServerConfig>,
}

/// 前台（Conversation）的行为
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConversationSection {
    /// 用户发起的审查请求怎么处理：reviewer（交给独立审查）/ direct（直接回答）/ auto（短内容直接回答）
    #[serde(default)]
    pub review_requests: crate::prompts::ReviewMode,
    /// 直接回答时是否边生成边显示（推理服务不支持流式时会自动退回一次性返回）
    #[serde(default = "d_true")]
    pub stream_replies: bool,
    /// FT 实验 B：路由后按确定性规则检查任务描述，把风险只升不降（删除 / 对外发送 / 部署 → high，
    /// 写文件 / 改代码 → 至少 medium）。默认不开。
    #[serde(default)]
    pub risk_rules: bool,
    /// FT.5：路由不直接选 L1–L4，改为回答"需要取数工具吗""需要生成文档吗"两个是/否问题，
    /// 由代码按现有定义算出类别。与是否思考无关。默认不开。
    #[serde(default)]
    pub route_class_questions: bool,
    /// FT.5b：general 任务的类别改由路由列出的工具清单算出（有 write_file 以外的工具 = 要取数；
    /// 有 write_file 或模型给 L3/L4 = 要文档）。只改结果，不改发给模型的请求。默认不开。
    #[serde(default)]
    pub route_class_from_tools: bool,
    /// AG.4：在对话里管理助手（"把 Cursor 接进来"等）。会改变前台判断的 schema，默认关；
    /// 用户本机评测达标后再决定是否打开
    #[serde(default)]
    pub agent_management: bool,
    /// conversation-memory 5.1（REQ-conversation-memory-01，2026-11-23 用户确认默认开）：
    /// 回答路径注入同会话未撤回任务链接的回执摘要（数据，非指令）
    #[serde(default = "d_true")]
    pub session_materials: bool,
    /// 资料块估算 token 上限，超出先截资料正文（页眉保留）
    #[serde(default = "d_materials_max_tokens")]
    pub session_materials_max_tokens: u32,
    /// 资料源读取时限；超时本轮不带资料、回答照常
    #[serde(default = "d_materials_timeout_ms")]
    pub session_materials_timeout_ms: u64,
    /// 5.2b：风格卡估算 token 上限（生效的 preference/style 注入）
    #[serde(default = "d_style_max_tokens")]
    pub session_materials_style_max_tokens: u32,
    /// 5.3：内省发现按相关性注入的条数上限（独立计数）
    #[serde(default = "d_findings_max")]
    pub session_materials_findings_max: u32,
    /// S4：判断路径注入会话资料极简清单（2026-11-24 用户确认默认开；E0 对比掉点再关）
    #[serde(default = "d_true")]
    pub session_materials_judge: bool,
    /// S5-route：路由上下文追加会话资料线索（2026-11-24 用户确认默认开）
    #[serde(default = "d_true")]
    pub session_materials_route: bool,
    /// S6-exec：general 任务上下文追加完整资料块（2026-11-24 用户确认默认开；512 上限）
    #[serde(default = "d_true")]
    pub session_materials_exec: bool,
    #[serde(default = "d_exec_max_tokens")]
    pub session_materials_exec_max_tokens: u32,
}

impl Default for ConversationSection {
    fn default() -> Self {
        Self {
            review_requests: Default::default(),
            stream_replies: true,
            risk_rules: false,
            route_class_questions: false,
            route_class_from_tools: false,
            agent_management: false,
            session_materials: true,
            session_materials_max_tokens: d_materials_max_tokens(),
            session_materials_timeout_ms: d_materials_timeout_ms(),
            session_materials_style_max_tokens: d_style_max_tokens(),
            session_materials_findings_max: d_findings_max(),
            session_materials_judge: true,
            session_materials_route: true,
            session_materials_exec: true,
            session_materials_exec_max_tokens: d_exec_max_tokens(),
        }
    }
}

fn d_materials_max_tokens() -> u32 {
    512
}
fn d_materials_timeout_ms() -> u64 {
    300
}
fn d_style_max_tokens() -> u32 {
    200
}
fn d_findings_max() -> u32 {
    2
}
fn d_exec_max_tokens() -> u32 {
    512
}

impl AppConfig {
    pub fn load(path: &Path) -> Result<Self> {
        let text = std::fs::read_to_string(path)
            .with_context(|| format!("无法读取配置文件 {}", path.display()))?;
        let (cfg, unknown) =
            Self::parse(&text).with_context(|| format!("配置文件格式错误 {}", path.display()))?;
        for key in unknown {
            tracing::warn!(event = "config.unknown_key", code = an_core::codes::CONFIG_UNKNOWN_KEY, key = %key, "配置中有不认识的字段，已忽略（可能是拼写错误或旧版本的写法）");
        }
        Ok(cfg)
    }

    /// 解析配置，同时返回被忽略的（不认识的）字段路径，例如 `agents.prefer`
    pub fn parse(text: &str) -> Result<(Self, Vec<String>)> {
        let mut unknown = vec![];
        let de = toml::Deserializer::parse(text)?;
        let cfg = serde_ignored::deserialize(de, |path| unknown.push(path.to_string()))?;
        Ok((cfg, unknown))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerConfig {
    #[serde(default = "d_bind")]
    pub bind: String,
    /// SQLite 数据库路径
    #[serde(default = "d_db")]
    pub db_path: PathBuf,
    /// 前端构建产物目录（`web/dist`），不存在时只提供 API
    #[serde(default = "d_static")]
    pub static_dir: PathBuf,
}
fn d_bind() -> String {
    "127.0.0.1:8787".into()
}
fn d_db() -> PathBuf {
    "data/agentnexus.db".into()
}
fn d_static() -> PathBuf {
    "web/dist".into()
}
impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            bind: d_bind(),
            db_path: d_db(),
            static_dir: d_static(),
        }
    }
}

/// 各角色使用的模型名；不填则使用 `[llm].model`
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ModelOverrides {
    /// 前台判断"这一轮做什么"（输出很短，适合用小而快的模型）
    pub conversation: Option<String>,
    /// 直接回答用户时生成回复（不填则与 conversation 相同）
    pub reply: Option<String>,
    pub router: Option<String>,
    pub general: Option<String>,
    pub reviewer: Option<String>,
    /// MOM 车间 DES 审核层使用的 AI 审核模型；不填则用 `[llm].model`（与 MOM 主 agent 同模型，报告标注"非独立审核"）
    pub mom_reviewer: Option<String>,
    /// 各角色的服务地址；不填则使用 `[llm].base_url`
    #[serde(default)]
    pub base_urls: ModelBaseUrls,
}

/// `[routing]`：每个角色用哪个后端（后端名见 `[backends.<名字>]`）
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RoutingConfig {
    /// 前台判断（也用于汇总任务结果）
    pub conversation: Option<String>,
    /// 直接回答用户；不写则与 conversation 相同
    pub reply: Option<String>,
    pub router: Option<String>,
    pub general: Option<String>,
    pub reviewer: Option<String>,
}

/// 各角色使用的 llama.cpp 服务地址（模型跑在不同实例/端口时用）
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ModelBaseUrls {
    pub conversation: Option<String>,
    pub reply: Option<String>,
    pub router: Option<String>,
    pub general: Option<String>,
    pub reviewer: Option<String>,
}

impl ModelOverrides {
    /// 回复角色的 (模型名, 服务地址)：没单独配置模型时与 conversation 完全一致；
    /// 配置了自己的模型则只用自己的地址（不继承 conversation 的，避免模型和服务对不上）
    pub fn reply_target(&self) -> (Option<&str>, Option<&str>) {
        if self.reply.is_some() {
            (self.reply.as_deref(), self.base_urls.reply.as_deref())
        } else {
            (
                self.conversation.as_deref(),
                self.base_urls
                    .reply
                    .as_deref()
                    .or(self.base_urls.conversation.as_deref()),
            )
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AgentsConfig {
    #[serde(default)]
    pub general: GeneralConfig,
    #[serde(default)]
    pub reviewer: ToggleConfig,
    #[serde(default)]
    pub coding: CodingSection,
    /// 执行组：每个角色由哪些 agent 来做（第一个是主力，后面是待命的备份，必须同类型）。
    /// 例如 `coding = "opencode"` 或 `general = ["hermes@mac-a", "hermes@mac-b"]`。
    /// 不配置的角色使用该角色第一个可用的 agent。
    #[serde(default)]
    pub assign: BTreeMap<String, OneOrMany>,
}

/// 配置里既可以写一个字符串，也可以写字符串数组
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum OneOrMany {
    One(String),
    Many(Vec<String>),
}

impl OneOrMany {
    pub fn to_vec(&self) -> Vec<String> {
        match self {
            OneOrMany::One(s) => vec![s.clone()],
            OneOrMany::Many(v) => v.clone(),
        }
    }
}

impl AgentsConfig {
    /// 执行组配置（角色 → 成员 id 列表）；角色名写错时启动报错
    pub fn assign_map(&self) -> Result<BTreeMap<String, Vec<String>>> {
        let mut m = BTreeMap::new();
        for (role, members) in &self.assign {
            if an_core::Role::parse(role).is_none() {
                anyhow::bail!("[{}] [agents.assign] 中的角色 `{role}` 不存在，只能是 general / coding / reviewer", an_core::codes::POOL_CONFIG);
            }
            m.insert(role.clone(), members.to_vec());
        }
        Ok(m)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeneralConfig {
    #[serde(default = "d_true")]
    pub enabled: bool,
    /// 工具循环最大步数
    #[serde(default = "d_steps")]
    pub max_steps: usize,
    /// 研究报告全文检索次数上限（去重后）
    #[serde(default = "d_report_searches")]
    pub report_max_searches: usize,
    /// 研究报告同时写作的章节数
    #[serde(default = "d_report_parallel")]
    pub report_parallel: usize,
    /// 文件工具只能访问这个目录
    #[serde(default = "d_ws")]
    pub workspace_dir: PathBuf,
    /// 同时最多执行几个任务（受本地模型并发能力限制）
    #[serde(default = "d_general_concurrency")]
    pub max_concurrent: u32,
    /// `websearch` 可执行文件。不在 PATH 上或留空时，不注册联网工具
    #[serde(default = "d_websearch_command")]
    pub websearch_command: String,
    /// 一次搜索或抓取的超时（秒）
    #[serde(default = "d_websearch_timeout")]
    pub websearch_timeout_secs: u64,
}
fn d_websearch_command() -> String {
    "websearch".into()
}
fn d_websearch_timeout() -> u64 {
    45
}
fn d_general_concurrency() -> u32 {
    4
}
fn d_true() -> bool {
    true
}
fn d_steps() -> usize {
    6
}
fn d_report_searches() -> usize {
    6
}
fn d_report_parallel() -> usize {
    3
}
fn d_ws() -> PathBuf {
    "workspace/files".into()
}
impl Default for GeneralConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            max_steps: d_steps(),
            report_max_searches: d_report_searches(),
            report_parallel: d_report_parallel(),
            workspace_dir: d_ws(),
            max_concurrent: d_general_concurrency(),
            websearch_command: d_websearch_command(),
            websearch_timeout_secs: d_websearch_timeout(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToggleConfig {
    #[serde(default = "d_true")]
    pub enabled: bool,
}
impl Default for ToggleConfig {
    fn default() -> Self {
        Self { enabled: true }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CodingSection {
    #[serde(default = "d_true")]
    pub enabled: bool,
    #[serde(flatten)]
    pub cfg: CodingConfig,
}
impl Default for CodingSection {
    fn default() -> Self {
        Self {
            enabled: true,
            cfg: CodingConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrchestratorConfig {
    /// Reviewer 判定 fail 后最多返工几轮（0 表示不返工）
    #[serde(default = "d_rounds")]
    pub max_review_rounds: u32,
    /// 构建上下文时带上最近多少条消息
    #[serde(default = "d_history")]
    pub history_messages: usize,
    /// 单个任务（含返工）的总超时
    #[serde(default = "d_task_timeout")]
    pub task_timeout_secs: u64,
    /// 风险达到该等级的任务需要人工审批后才执行
    #[serde(default = "d_approval")]
    pub approval_risk: Risk,
    /// WP7 方案 C：重启后把未起跑的单任务（CREATED/QUEUED，非模板家族）重新排队执行。
    /// 设为 false 恢复 T-81 语义（未起跑任务也标记失败并写原因交付）
    #[serde(default = "d_true")]
    pub resume_queued_on_restart: bool,
}
fn d_rounds() -> u32 {
    1
}
fn d_history() -> usize {
    12
}
fn d_task_timeout() -> u64 {
    1800
}
fn d_approval() -> Risk {
    Risk::High
}
impl Default for OrchestratorConfig {
    fn default() -> Self {
        Self {
            max_review_rounds: d_rounds(),
            history_messages: d_history(),
            task_timeout_secs: d_task_timeout(),
            approval_risk: d_approval(),
            resume_queued_on_restart: true,
        }
    }
}

/// ACP 接入配置。新手什么都不用写：默认会自动发现本机已安装的常见 ACP agent。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AcpSection {
    /// 自动发现内置预设（opencode、hermes、pi-acp）中本机已安装的 agent
    #[serde(default = "d_true")]
    pub auto_detect: bool,
    /// 自定义 agent；id 与预设相同时覆盖预设
    #[serde(default)]
    pub agents: Vec<AcpConfig>,
}
impl Default for AcpSection {
    fn default() -> Self {
        Self {
            auto_detect: true,
            agents: vec![],
        }
    }
}

/// 局域网节点配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NodesSection {
    /// 自动发现局域网中的节点（mDNS）。有的网络会屏蔽组播，此时可以在界面上按地址手动添加
    #[serde(default = "d_true")]
    pub discovery: bool,
    /// 多久检查一次已配对节点是否在线（秒）
    #[serde(default = "d_refresh")]
    pub refresh_secs: u64,
}
fn d_refresh() -> u64 {
    15
}
impl Default for NodesSection {
    fn default() -> Self {
        Self {
            discovery: true,
            refresh_secs: d_refresh(),
        }
    }
}

/// 日志配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoggingSection {
    /// JSON 日志文件目录（按天滚动）；设为空字符串表示不写文件
    #[serde(default = "d_log_dir")]
    pub dir: String,
    /// 日志级别：error / warn / info / debug（环境变量 RUST_LOG 优先）
    #[serde(default = "d_log_level")]
    pub level: String,
}
fn d_log_dir() -> String {
    "logs".into()
}
fn d_log_level() -> String {
    "info".into()
}
impl Default for LoggingSection {
    fn default() -> Self {
        Self {
            dir: d_log_dir(),
            level: d_log_level(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 配置模板必须始终能被解析（防止改模板时写错）
    #[test]
    fn example_config_parses() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../config.example.toml");
        let text = std::fs::read_to_string(&path).unwrap();
        let (cfg, unknown) = AppConfig::parse(&text).expect("config.example.toml 解析失败");
        assert!(unknown.is_empty(), "配置模板中有不认识的字段：{unknown:?}");
        assert!(cfg.acp.auto_detect);
        assert!(cfg.agents.assign_map().unwrap().is_empty());
        assert!(cfg.nodes.discovery);
        assert_eq!(cfg.logging.dir, "logs");
        assert_eq!(
            cfg.conversation.review_requests,
            crate::prompts::ReviewMode::Reviewer
        );
        assert!(cfg.conversation.stream_replies);
        assert_eq!(cfg.llm.base_url, "http://127.0.0.1:8098/v1");
    }
}

#[cfg(test)]
mod assign_tests {
    use super::*;

    #[test]
    fn assign_accepts_one_or_many_and_checks_role() {
        let a: AgentsConfig = toml::from_str(
            "[assign]\ncoding = \"opencode\"\ngeneral = [\"hermes@a\", \"hermes@b\"]",
        )
        .unwrap();
        let m = a.assign_map().unwrap();
        assert_eq!(m["coding"], ["opencode"]);
        assert_eq!(m["general"], ["hermes@a", "hermes@b"]);
        let bad: AgentsConfig = toml::from_str("[assign]\ncodeing = \"x\"").unwrap();
        assert!(bad
            .assign_map()
            .unwrap_err()
            .to_string()
            .contains("E_POOL_CONFIG"));
    }
}

#[cfg(test)]
mod model_endpoint_tests {
    use super::*;

    const TWO_SERVERS: &str = "[llm]\nbase_url = \"http://big/v1\"\nmodel = \"big\"\n\
        [models]\nconversation = \"small\"\n[models.base_urls]\nconversation = \"http://small/v1\"\n";

    #[test]
    fn base_urls_parse_per_role() {
        let (cfg, unknown) = AppConfig::parse(TWO_SERVERS).unwrap();
        assert!(unknown.is_empty(), "{unknown:?}");
        assert_eq!(cfg.models.conversation.as_deref(), Some("small"));
        assert_eq!(
            cfg.models.base_urls.conversation.as_deref(),
            Some("http://small/v1")
        );
        assert!(cfg.models.base_urls.general.is_none());
    }

    #[test]
    fn unknown_role_in_base_urls_is_reported() {
        let (_, unknown) = AppConfig::parse(
            "[llm]\nbase_url = \"x\"\nmodel = \"m\"\n[models.base_urls]\nconvo = \"y\"",
        )
        .unwrap();
        assert_eq!(unknown, ["models.base_urls.convo"]);
    }

    #[test]
    fn reply_follows_conversation_when_not_configured() {
        let (cfg, _) = AppConfig::parse(TWO_SERVERS).unwrap();
        let (model, url) = cfg.models.reply_target();
        assert_eq!(model, Some("small"));
        assert_eq!(url, Some("http://small/v1"));
    }

    #[test]
    fn reply_with_own_model_does_not_inherit_conversation_url() {
        let mut m: ModelOverrides = toml::from_str("conversation = \"small\"\nreply = \"other\"\n[base_urls]\nconversation = \"http://small/v1\"").unwrap();
        let (model, url) = m.reply_target();
        assert_eq!(model, Some("other"));
        assert_eq!(url, None);
        m.base_urls.reply = Some("http://r/v1".into());
        assert_eq!(m.reply_target().1, Some("http://r/v1"));
    }
}

#[cfg(test)]
mod unknown_key_tests {
    use super::*;

    #[test]
    fn reports_unknown_keys() {
        let (_, unknown) = AppConfig::parse("[llm]\nbase_url = \"x\"\nmodel = \"m\"\n[agents.prefer]\ncoding = \"a\"\n[agents.general]\nmax_stpes = 3").unwrap();
        assert_eq!(unknown, ["agents.prefer", "agents.general.max_stpes"]);
    }
}
