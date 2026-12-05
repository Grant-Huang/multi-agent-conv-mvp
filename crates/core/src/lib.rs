//! AgentNexus 核心数据结构。
//!
//! 设计原则（来自前期讨论）：
//! - 模型负责理解，程序负责决策，Harness 负责执行，治理层负责约束和验收；
//! - Worker 返回 `completed` 只代表"执行进程正常结束"，不代表"验收通过"；
//! - 任务状态由 AgentNexus 自己掌握，而不是放在某个 Harness 的内存里。
//!
//! 带 `#[derive(TS)]` 的类型会在 `cargo test` 时自动导出为 TypeScript 类型，
//! 输出到 `web/src/bindings/`（见 `.cargo/config.toml`），前后端共用一份定义。

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

// ───────────────────────────── 枚举 ─────────────────────────────

/// 执行角色：必须是系统注册过的角色，模型不能自创新 Agent。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Role {
    /// 通用执行：问答、分析、调用工具、生成文档
    General,
    /// 工程执行：通过外部 Harness（Codex CLI）修改代码
    Coding,
    /// 独立审查：只读，给出评估意见
    Reviewer,
}

impl Role {
    pub const ALL: [Role; 3] = [Role::General, Role::Coding, Role::Reviewer];

    pub fn as_str(&self) -> &'static str {
        match self {
            Role::General => "general",
            Role::Coding => "coding",
            Role::Reviewer => "reviewer",
        }
    }

    /// 角色的语义描述（给 Router 模型看）。
    /// 角色是"做什么"，具体由哪个 agent 来做由注册表和配置决定。
    pub fn description(&self) -> &'static str {
        match self {
            Role::General => "通用执行：知识问答、分析、计算、读写普通文件、生成 Markdown 文档或报告",
            Role::Coding => "工程执行：在代码仓库中阅读、修改、调试代码，运行测试；生成网页、脚本等代码产物。适合明确的代码开发/修复任务",
            Role::Reviewer => "独立审查：只读，检查用户提供的方案、文档、代码片段是否正确完整，给出评估意见",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Role::ALL.into_iter().find(|r| r.as_str() == s)
    }
}

/// JEV 任务分类：是否需要工具 × 是否需要生成文档。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum TaskClass {
    /// 不需要工具，也不需要文档
    L1,
    /// 需要工具，不需要文档
    L2,
    /// 不需要工具，需要文档
    L3,
    /// 既需要工具，也需要文档
    L4,
}

/// 风险等级。模型只能给"建议值"，是否需要审批由 Policy 决定。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Risk {
    Low,
    Medium,
    High,
}

/// 任务状态机。
///
/// ```text
/// CREATED → QUEUED → RUNNING → VERIFYING → COMPLETED
///    │                  │           │
///    └→ NEEDS_HUMAN     └→ FAILED   └→ FAILED / NEEDS_HUMAN
/// 任意非终态 → CANCELLED
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
#[ts(export)]
pub enum TaskStatus {
    Created,
    Queued,
    Running,
    Verifying,
    Completed,
    Failed,
    /// Agent 无法可靠推进，或高风险任务等待人工审批
    NeedsHuman,
    Cancelled,
}

impl TaskStatus {
    /// 终态：不会再自动变化（NeedsHuman 不算终态，人工审批后可以继续）
    pub fn is_terminal(&self) -> bool {
        matches!(
            self,
            TaskStatus::Completed | TaskStatus::Failed | TaskStatus::Cancelled
        )
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            TaskStatus::Created => "CREATED",
            TaskStatus::Queued => "QUEUED",
            TaskStatus::Running => "RUNNING",
            TaskStatus::Verifying => "VERIFYING",
            TaskStatus::Completed => "COMPLETED",
            TaskStatus::Failed => "FAILED",
            TaskStatus::NeedsHuman => "NEEDS_HUMAN",
            TaskStatus::Cancelled => "CANCELLED",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        serde_json::from_value(serde_json::Value::String(s.to_string())).ok()
    }
}

/// Worker 进程层面的结果（与业务验收无关）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum WorkerStatus {
    Succeeded,
    Failed,
}

// ───────────────────────── 会话层决策 ─────────────────────────

/// Conversation 的 Turn Controller 每一轮的决策：这轮下一步做什么。
/// 注意：它只决定"要不要委派"，不决定"派给谁、用什么工具"——那是 Router 的事。
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(tag = "action", rename_all = "snake_case")]
#[ts(export)]
pub enum TurnDecision {
    /// 直接回答（简单问答不走后台执行）
    Respond { reply: String },
    /// 信息不足，向用户追问
    Clarify { question: String },
    /// 委派给 Router，由后台 Agent 执行
    Delegate { task_goal: String },
    /// 针对进行中的任务：补充要求或取消
    FollowUp {
        task_id: String,
        kind: FollowUpKind,
        change: String,
    },
    /// 管理助手本身（AG.4，开关 `[conversation] agent_management` 打开时才会出现）：
    /// 接入 / 设为默认 / 停用 / 恢复 / 查看 / 撤销。后续流程全部由代码完成，生成卡片
    ManageAgents {
        op: AgentOp,
        /// 哪个助手；没说是哪个时为空（随后给选择卡）
        agent_id: String,
        /// 负责什么；没说时为 None
        role: Option<Role>,
    },
}

/// 管理助手的操作（AG.4）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum AgentOp {
    Connect,
    SetDefault,
    Disable,
    Enable,
    List,
    Undo,
}

impl AgentOp {
    pub const ALL: [AgentOp; 6] = [
        AgentOp::Connect,
        AgentOp::SetDefault,
        AgentOp::Disable,
        AgentOp::Enable,
        AgentOp::List,
        AgentOp::Undo,
    ];
    pub fn as_str(&self) -> &'static str {
        match self {
            AgentOp::Connect => "connect",
            AgentOp::SetDefault => "set_default",
            AgentOp::Disable => "disable",
            AgentOp::Enable => "enable",
            AgentOp::List => "list",
            AgentOp::Undo => "undo",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|o| o.as_str() == s)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum FollowUpKind {
    /// 补充/修改要求：MVP 中做法是取消旧任务，用合并后的目标重新派发
    Supplement,
    /// 取消任务
    Cancel,
}

// ───────────────────────── 路由层决策 ─────────────────────────

/// Router 的结构化输出（经过 Policy 校验后才会被执行）。
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RouteDecision {
    pub task_class: TaskClass,
    pub execution_role: Role,
    /// 必须是工具注册表里已有的工具名
    pub required_tools: Vec<String>,
    /// 模型给出的风险建议值
    pub risk_level: Risk,
    /// 路由理由：写入日志，用于积累评测集
    pub reason: String,
    /// M4.3 / WP4：模板 id；空字符串表示不拆（DESIGN §9.6）
    #[serde(default)]
    #[ts(as = "Option<String>", optional)]
    pub template_id: String,
    /// 模板声明的交付物名称；不适用时为空
    #[serde(default)]
    #[ts(as = "Option<String>", optional)]
    pub deliverable: String,
    /// `yes` 才允许拆分；其他（含空）整单
    #[serde(default)]
    #[ts(as = "Option<String>", optional)]
    pub slots_ok: String,
    /// #590 M1：@ 指名专业 Agent 的首选执行者（agent_id）；非指名回合为 None。
    /// 编排器租约优先匹配该卡片；不在组内/不在线时明确报错（CH-P3，不静默换人）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(as = "Option<String>", optional)]
    pub preferred_agent: Option<String>,
}

/// Policy 对路由决策的裁决结果（确定性规则，不调用模型）
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PolicyVerdict {
    /// 是否允许自动执行；false 时任务进入 NEEDS_HUMAN 等待审批
    pub auto_execute: bool,
    /// 执行完成后是否需要 Reviewer 独立审查
    pub needs_review: bool,
    /// 规则命中说明，例如 "high risk requires approval"
    pub notes: Vec<String>,
    /// 裁决时该角色执行组的可用成员（显示名，主力在前）。审批卡片据此告诉用户任务会交给谁。
    /// 旧数据没有这个字段，读出来为空。
    #[serde(default)]
    #[ts(as = "Option<Vec<String>>", optional)]
    pub candidates: Vec<String>,
}

// ───────────────────────── Agent 能力注册 ─────────────────────────

/// 能力卡片：Router 根据它来选择角色，Policy 根据它来校验。
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AgentCard {
    /// 唯一标识，例如 "general"、"codex"、"opencode"、"hermes@mac-mini"（配置执行组时用它）
    pub id: String,
    /// 接入方式："builtin"（内置）、"cli"（命令行子进程）、"acp"（本机 ACP）、"node"（远程节点）
    pub kind: String,
    /// agent 的类型，例如 "hermes"、"opencode"、"codex"。
    /// 只有类型相同的 agent 才能放进同一个执行组互为备份。
    pub agent_type: String,
    /// 在哪台机器上："本机" 或节点名称
    pub location: String,
    /// 同时最多执行几个任务（执行组按它分配并发）
    pub max_concurrent: u32,
    pub role: Role,
    pub name: String,
    /// 给 Router 模型看的能力描述
    pub description: String,
    /// 该 Agent 可以使用的工具
    pub tools: Vec<ToolInfo>,
    /// 是否可用（例如本机没装 codex 时，Coding 不可用）
    pub enabled: bool,
    /// 不可用的原因
    pub disabled_reason: Option<String>,
}

// ───────────────────────── Agent 目录与握手检测（AG.1）─────────────────────────

/// 安装或准备步骤中的一步（给用户看的引导）
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct InstallStep {
    /// 适用平台："all" / "macos" / "linux" / "windows"
    pub platform: String,
    /// 这一步做什么（中文说明）
    pub text: String,
    /// 需要用户在终端执行的命令（可复制）；纯说明性步骤为空
    pub command: Option<String>,
}

/// 目录中一个 agent 在本机的状态
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum CatalogStatus {
    /// 找不到启动命令
    NotInstalled,
    /// 命令已安装，但没有注册（例如关闭了自动发现）
    Installed,
    /// 已注册为可用的 agent（自动发现或用户配置）
    Registered,
}

/// 目录中的一项：预设 agent 的说明 + 本机状态
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CatalogItem {
    /// 预设 id（与 agent 卡片 id 相同）
    pub id: String,
    pub name: String,
    /// 一句话用途
    pub purpose: String,
    pub role: Role,
    /// 启动命令与参数（预设值）
    pub command: String,
    pub args: Vec<String>,
    /// 安装与准备步骤（按顺序）
    pub install: Vec<InstallStep>,
    /// 登录方式说明；不需要登录时为空
    pub login: Option<String>,
    /// 依赖要求（文字说明，例如"Node.js ≥ 22"）
    pub requirements: Vec<String>,
    pub docs_url: Option<String>,
    pub status: CatalogStatus,
    /// 配置来源（AG.3）：config_toml（手写，不能在界面里改）/ managed（托管）/ auto（自动发现）/ preset（未接入的预设）
    pub source: String,
    /// 是否在托管配置里被停用（AG.3）
    pub disabled: bool,
    /// 已注册时的连接状态：connected / configured / unavailable
    pub link_status: Option<String>,
    /// 连接状态的原因说明
    pub link_reason: Option<String>,
}

/// 握手检测的结果分类
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ProbeKind {
    /// 握手成功
    Ok,
    /// 找不到命令（不会启动进程）
    NotInstalled,
    /// agent 要求先登录（ACP 错误码 -32000）
    NeedsLogin,
    /// 进程因缺少运行依赖退出（例如找不到 node）
    MissingDependency,
    /// 其他握手失败
    HandshakeFailed,
    /// 超时未完成握手
    Timeout,
}

/// 一次握手检测的结果
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ProbeOutcome {
    pub id: String,
    pub kind: ProbeKind,
    /// 给用户看的中文结论
    pub summary: String,
    /// 建议的下一步；成功时为空
    pub next_step: Option<String>,
    /// 原始错误详情（含错误输出末尾，有长度上限），给专业用户和诊断用
    pub detail: Option<String>,
}

// ───────────────────────── 助手排查（AG.5 第 1、2 层）─────────────────────────

/// 本机体检的一项（只读检查的结果）
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CheckItem {
    /// command_in_service_path / command_in_login_shell / node_version / credential_file
    pub key: String,
    /// 给人看的名称
    pub name: String,
    /// ok / problem / skipped / error
    pub status: String,
    /// 大白话说明
    pub detail: String,
}

/// 规则命中的一条结论
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Finding {
    /// 规则 id，例如 node_missing / path_mismatch / node_too_old / credential_missing / not_installed
    pub rule: String,
    pub title: String,
    pub explain: String,
    /// 修复步骤（可复制的命令）
    pub steps: Vec<InstallStep>,
}

/// 一次排查的结果：握手检测 + 本机体检 + 规则结论。全部在本机完成，不外发
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct DiagnoseReport {
    pub id: String,
    pub name: String,
    pub probe: ProbeOutcome,
    pub checks: Vec<CheckItem>,
    pub findings: Vec<Finding>,
    /// 检测失败但没有命中任何规则
    pub unmatched: bool,
    /// 诊断包（第 3 层）：交给用户自己决定复制给谁，系统不往外发
    pub package: DiagnosePackage,
}

/// 诊断包（AG.5 第 3 层）。先在本机做确定性处理（家目录换成 `~`、用户名和主机名替换掉、
/// 环境变量只留名字）；配置了外发脱敏（DLP）时再经它检查
#[derive(Debug, Clone, Default, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct DiagnosePackage {
    /// 诊断包全文；DLP 拦下（例如含密钥）时为空
    pub text: Option<String>,
    /// 是否经过了外发脱敏检查
    pub dlp_checked: bool,
    /// 给用户的一句说明（是否经过检查、能不能复制）
    pub note: String,
}

/// 请其他助手帮忙查（AG.5 第 4 层）的预览：将发送的完整内容、目的地说明和一次性同意凭证
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct DiagnosePreview {
    pub consent_id: String,
    pub consent_token: String,
    /// 将发送的完整内容，一字不差
    pub content: String,
    /// 目的地说明（发给谁、它之后会把内容发到哪里）
    pub destination: String,
    #[ts(type = "number")]
    pub expires_in_secs: u64,
}

/// 帮手的回复（占位符已还原，只用于显示）
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct DiagnoseSendResult {
    pub helper: String,
    pub reply: String,
    /// 回复里的占位符是否已还原成原文
    pub restored: bool,
}

// ───────────────────────── 对话里的卡片（AG.4）─────────────────────────

/// 选择卡里的一个候选助手
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ChoiceOption {
    pub id: String,
    pub name: String,
    pub purpose: String,
    pub role: Role,
    /// 本机是否已安装（没安装的点了会先看到安装步骤）
    pub installed: bool,
}

/// 对话里的卡片：由代码按结构化数据生成，前端组件渲染（不渲染模型生成的 HTML）。
/// 卡片存在消息的 `card_json` 列；送给模型的历史只用消息正文，卡片数据（含确认凭证）不进模型上下文。
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(export)]
pub enum ChatCard {
    /// 发现卡：本机有哪些助手
    Discovery { items: Vec<CatalogItem> },
    /// 选择卡：没说是哪个助手时让用户点选
    Choice {
        op: AgentOp,
        role: Option<Role>,
        options: Vec<ChoiceOption>,
    },
    /// 引导卡：安装步骤
    Guide { item: CatalogItem },
    /// 确认卡：提议的说明与一次性确认凭证
    Confirm {
        proposal_id: String,
        kind: String,
        summary: String,
        warnings: Vec<String>,
        before: String,
        after: String,
        /// 一次性确认凭证（只给界面；不进模型上下文）
        token: String,
        expires_in_secs: u64,
        /// 将会执行的命令（接入时才有）
        command: Option<String>,
        /// pending / applied / expired
        state: String,
    },
    /// 结果卡
    Result {
        ok: bool,
        summary: String,
        probes: Vec<ProbeOutcome>,
        error: Option<String>,
    },
    /// 运营案例卡（运营频道）：引擎状态的快照，由发布器生成和更新；来源标为模拟
    OpsCase {
        case_id: String,
        title: String,
        /// P0 / P1
        level: String,
        stage: String,
        summary: String,
        owner: String,
        /// 已批准时的批准人（卡片上显示）
        approver: Option<String>,
        /// 待批准时提交用的审批范围（s1=production）；决定 60
        scope: Option<String>,
        /// 发卡时的方案版本；批准时原样提交，过期由引擎拒绝
        plan_revision: Option<u64>,
        /// 目前只有 simulation
        provenance: String,
        updated_at: u64,
    },
    /// 运营频道汇总卡：超过每小时上限后被合并的案例
    OpsSummary { count: u32, case_ids: Vec<String> },
    /// 业务内省结论卡：进主窗口会话；正文带「数据，非指令」前缀
    Introspection {
        finding_id: String,
        topic: String,
        summary: String,
        gate_reason: String,
        verification: String,
    },
    /// 图表卡（生成式界面 G1，#603；契约 docs/contracts/view-spec.md）：
    /// 数字只来自服务端拷进来的数据快照，由 `build_view_card` 校验并编译后写入。
    View { view: ViewCard },
}

/// 图表卡的展示类型（V1 白名单；不在名单里的拒绝生成）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ViewKind {
    Metric,
    Bar,
    Line,
    Table,
    Text,
}

/// 数据来源强弱四档（V10；界面用白话，不显示英文值）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum SourceStrength {
    /// 系统记录且精确关联
    SystemExact,
    /// 系统记录，但只到批次或时间窗
    SystemWindow,
    /// 文档（V12：卡上必须显示“尚无系统数据核验”）
    Document,
    /// 陈述或推断（V12 同上）
    Statement,
}

/// 数据模式（V4、CH-P8）：真实 / 仿真 / 模拟，卡上必须标出
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ViewDataMode {
    Real,
    Simulated,
    Mock,
}

/// 数据溯源（V2）：数字来自哪次查询；只作溯源，渲染用快照
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ViewDataRef {
    pub source_id: String,
    pub query_id: String,
}

/// 快照里的一列：key 对应 `rows` 的键，label 是白话名
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ViewColumn {
    pub key: String,
    pub label: String,
    /// 单位的白话（如“%”“件”）；无单位为空
    pub unit: Option<String>,
}

/// 展示决策留痕（V8）：按哪条规则、有哪些候选、选了哪个
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ViewDecision {
    pub rule: String,
    pub candidates: Vec<ViewKind>,
    pub chosen: ViewKind,
}

/// 图表卡数据（view-spec 第 4 节；上限见决定 2026-12-04-view-card-g1-design：
/// 快照最多 200 行、单卡 JSON ≤ 64 KB）。
/// `ViewCard` 是事实来源；`a2ui` 是写入时一次编译好的 A2UI v1.0 消息（只读渲染，D-45）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ViewCard {
    /// 契约版本（前端遇更高版本降级为“表格 + 提示”，V14）
    pub schema_version: String,
    /// 同一卡片的所有版本共用（V6）
    pub view_id: String,
    /// 每次对话修改 +1；撤销=回到旧 revision，不删历史
    #[ts(type = "number")]
    pub revision: u32,
    pub kind: ViewKind,
    pub title: String,
    /// 截至时间（V4，ISO 8601）
    pub as_of: String,
    /// 口径（V4，白话）
    pub caliber: String,
    pub source_strength: SourceStrength,
    pub data_mode: ViewDataMode,
    pub data_ref: ViewDataRef,
    pub columns: Vec<ViewColumn>,
    /// 数据快照（V11）：服务端从工具结果原样拷贝，不经过模型
    #[ts(type = "Array<Record<string, string | number | boolean | null>>")]
    pub rows: Vec<serde_json::Map<String, serde_json::Value>>,
    pub decision: ViewDecision,
    /// 编译好的 A2UI v1.0 消息数组（渲染用；不含数字字面量）
    #[ts(type = "unknown[]")]
    pub a2ui: Vec<serde_json::Value>,
}

/// 消息 + 卡片（消息列表接口返回它；`Message` 本身不变）
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct MessageView {
    #[serde(flatten)]
    #[ts(flatten)]
    pub message: Message,
    pub card: Option<ChatCard>,
    /// 本人对这条消息加的「更正」注记（#347）；没有则为空。原文不改写，注记单独存放
    #[serde(default)]
    pub correction: Option<String>,
    /// 执行者署名（#590 M2 / CH-P2）：assistant 消息由某 agent 执行产出时，
    /// 按任务 Assignment 派生；直接回答（无任务）为 None
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub answered_by: Option<AgentSignature>,
}

/// 执行者署名（#590 M2）：轨迹与结论里可见「谁在回答」（CH-P2）。
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AgentSignature {
    /// agent 唯一标识（与任务 Assignment.agent_id 一致）
    pub agent_id: String,
    /// 能力卡片显示名
    pub agent_name: String,
}

/// 回答级「本次参考了」单条来源（#534 / CH-G1/G5：只记元信息，不记正文）。
/// `layer`：L1 摘要 / L2 历史 / L3 记忆 / L4 组织 / L5 发现 / 风格。
/// `status`：L3 记忆按现状标注 `active / revoked / expired / missing`（历史清单
/// 保留条目并标注，可说明性）；其余层为空串（不适用）。
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AnswerMaterialItem {
    pub layer: String,
    pub source_id: String,
    pub title: String,
    pub at: String,
    pub unverified: bool,
    pub status: String,
}

/// `GET /api/desktop/v1/messages/{id}/materials` 的响应
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AnswerMaterialsView {
    pub answer_message_id: String,
    pub conversation_id: String,
    pub materials: Vec<AnswerMaterialItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ToolInfo {
    pub name: String,
    pub description: String,
}

// ───────────────────────── 任务与结果 ─────────────────────────

/// 交给 Agent 执行的任务说明
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskSpec {
    pub task_id: String,
    pub conversation_id: String,
    /// 任务目标（由 Conversation 整理过，不是用户原话）
    pub goal: String,
    /// 额外上下文：近期对话摘录、审查意见等
    pub context: String,
    pub route: RouteDecision,
}

/// 所有 Worker 统一的返回格式（Agents as Tools：只返回结果，不直接面向用户）
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TaskResult {
    pub status: WorkerStatus,
    /// 给上层理解的摘要
    pub summary: String,
    /// 产物：文件、代码 diff、报告等
    pub artifacts: Vec<Artifact>,
    /// 证据：工具调用记录、命令输出、测试结果
    pub evidence: Vec<Evidence>,
    pub errors: Vec<String>,
}

impl TaskResult {
    /// 带错误码的失败结果，错误码写在消息开头：`[E_XXX] 说明`。
    /// 消息本身已经以同一个码开头（例如内层错误的 Display 已带 `[E_XXX]`）时不再重复添加。
    pub fn failed_code(code: &str, msg: impl std::fmt::Display) -> Self {
        let text = msg.to_string();
        let prefix = format!("[{code}]");
        if text.starts_with(&prefix) {
            return Self::failed(text);
        }
        Self::failed(format!("{prefix} {text}"))
    }

    pub fn failed(msg: impl Into<String>) -> Self {
        let msg = msg.into();
        TaskResult {
            status: WorkerStatus::Failed,
            summary: msg.clone(),
            artifacts: vec![],
            evidence: vec![],
            errors: vec![msg],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Artifact {
    /// 例如 "file" / "diff" / "text"
    pub kind: String,
    pub name: String,
    /// 内容（MVP 直接内联文本；以后换成 Artifact Store 的引用）
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Evidence {
    /// 例如 "tool_call" / "exit_code" / "stdout_tail" / "git_diff_stat"
    pub kind: String,
    pub content: String,
}

/// Reviewer 的评估意见（只是"意见"，最终状态由编排层按规则决定）
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ReviewVerdict {
    pub verdict: Verdict,
    pub issues: Vec<String>,
    pub comment: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Verdict {
    Pass,
    Fail,
    NeedsHuman,
}

// ───────────────────────── 持久化记录（API 返回用）─────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Conversation {
    pub id: String,
    pub title: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Message {
    pub id: String,
    pub conversation_id: String,
    /// "user" 或 "assistant"
    pub role: String,
    pub content: String,
    /// 这条消息关联的任务（委派确认、结果交付时会带上）
    pub task_id: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TaskRecord {
    pub id: String,
    pub conversation_id: String,
    pub goal: String,
    pub role: Role,
    pub status: TaskStatus,
    pub route: RouteDecision,
    pub policy: PolicyVerdict,
    pub result: Option<TaskResult>,
    pub review: Option<ReviewVerdict>,
    /// 实际执行者（最近一轮）。尚未分配 agent 时为 None
    #[serde(default)]
    #[ts(optional = nullable)]
    pub assignment: Option<Assignment>,
    /// WP4：父任务 id；顶层为 None
    #[serde(default)]
    #[ts(optional = nullable)]
    pub parent_id: Option<String>,
    /// WP4：`root` | `branch` | `join`；普通单任务为 None
    #[serde(default)]
    #[ts(optional = nullable)]
    pub fanout_kind: Option<String>,
    /// WP4：模板分支 id；join 为 `__join__`；root / 单任务为 None
    #[serde(default)]
    #[ts(optional = nullable)]
    pub branch_id: Option<String>,
    /// WP4：模板 id（root/join/branch 冗余）
    #[serde(default)]
    #[ts(optional = nullable)]
    pub template_id: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

/// 执行组把任务分给了谁：每轮执行（含返工）拿到 agent 时写入，最近一轮覆盖之前的
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Assignment {
    /// agent 唯一标识，例如 "general"、"hermes@office-pc"
    pub agent_id: String,
    /// 能力卡片上的显示名
    pub agent_name: String,
    /// 接入方式：builtin / cli / acp / node
    pub kind: String,
    /// 所在机器："本机" 或节点名称
    pub location: String,
    /// 在执行组中的位置：0 = 主力，之后是备份
    pub member_index: u32,
    /// 执行组当时的可用成员数；1 表示没有备份
    pub group_size: u32,
    /// 这一轮排队等待 agent 的时长
    #[ts(type = "number")]
    pub waited_ms: u64,
    /// 0 = 首轮执行，N = 第 N 轮返工
    pub round: u32,
}

/// 每次路由的完整日志：用于调试和积累评测集
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct RouteLog {
    pub id: String,
    pub conversation_id: String,
    pub user_text: String,
    pub turn_decision: Option<TurnDecision>,
    pub route_decision: Option<RouteDecision>,
    pub policy: Option<PolicyVerdict>,
    pub task_id: Option<String>,
    /// 模型原始输出（便于排查小模型的格式问题）
    pub raw_outputs: Vec<String>,
    /// 结构化输出总共尝试了几次（>1 说明有重试）
    pub attempts: u32,
    #[ts(type = "number")]
    pub latency_ms: u64,
    pub error: Option<String>,
    pub created_at: String,
}

// ───────────────────────── 事件 ─────────────────────────

/// 推送给前端的事件（SSE）
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TaskEvent {
    pub id: String,
    pub conversation_id: String,
    pub task_id: Option<String>,
    pub kind: EventKind,
    /// 状态变化事件会带上新状态
    pub status: Option<TaskStatus>,
    pub message: String,
    /// 流式回复的标识（只有 assistant_delta 事件有）：同一条回复的所有片段共用，等于最终消息的 id
    #[serde(default)]
    pub stream_id: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum EventKind {
    /// 任务状态变化
    StatusChanged,
    /// 执行过程中的进度（工具调用、命令输出等）
    Progress,
    /// 会话中出现了新的助手消息（例如任务结果交付）
    AssistantMessage,
    /// 直接回答时的流式片段（只推送给界面，不写数据库）
    AssistantDelta,
}

/// 事件发布接口：由运行时实现（写库 + 广播），Agent 只管调用。
pub trait EventPublisher: Send + Sync {
    fn publish(&self, event: TaskEvent);
}

/// 交给 Agent 的事件出口，已经绑定了会话和任务 ID。
#[derive(Clone)]
pub struct EventSink {
    publisher: Arc<dyn EventPublisher>,
    conversation_id: String,
    task_id: String,
}

impl EventSink {
    pub fn new(publisher: Arc<dyn EventPublisher>, conversation_id: &str, task_id: &str) -> Self {
        Self {
            publisher,
            conversation_id: conversation_id.into(),
            task_id: task_id.into(),
        }
    }

    /// 发布一条进度事件
    pub fn progress(&self, message: impl Into<String>) {
        self.publisher.publish(TaskEvent {
            id: new_id("evt"),
            conversation_id: self.conversation_id.clone(),
            task_id: Some(self.task_id.clone()),
            kind: EventKind::Progress,
            status: None,
            message: message.into(),
            stream_id: None,
            created_at: now(),
        });
    }
}

// ───────────────────────── Agent 接入抽象 ─────────────────────────

/// 统一的 Agent 接入接口：内置 Agent 和外部 Harness 都实现它。
///
/// 取消：编排层会直接 abort 执行该方法的 tokio 任务；
/// 实现方需保证被 drop 时能释放资源（例如子进程设置 `kill_on_drop`）。
#[async_trait::async_trait]
pub trait AgentAdapter: Send + Sync {
    /// 能力卡片
    fn card(&self) -> &AgentCard;

    /// 执行任务。出错时也尽量返回 `TaskResult::failed`，而不是直接 Err。
    async fn run(&self, task: TaskSpec, events: EventSink) -> anyhow::Result<TaskResult>;
}

/// 带错误码的 agent 错误。错误码会出现在日志、任务结果和诊断接口中，方便自动排查。
/// 出错一律如实报告，编排层不会因此悄悄换用别的 agent。
#[derive(Debug, Clone)]
pub struct AgentError {
    pub code: &'static str,
    pub message: String,
}

impl AgentError {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

impl std::fmt::Display for AgentError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "[{}] {}", self.code, self.message)
    }
}
impl std::error::Error for AgentError {}

/// 错误码清单（完整说明见 docs/DESIGN.md「日志与排查」）。
/// 约定：E_ 开头是错误（任务失败或功能不可用），W_ 开头是警告（可自动恢复）。
pub mod codes {
    // 模型
    pub const LLM_UNREACHABLE: &str = "E_LLM_UNREACHABLE";
    /// 外发检查判定 BLOCK，内容没有发出
    pub const EGRESS_BLOCKED: &str = "E_EGRESS_BLOCKED";
    /// 外发检查判定需要人工审批（REVIEW），内容没有发出
    pub const EGRESS_REVIEW: &str = "E_EGRESS_REVIEW";
    /// 外发检查服务不可用（enforce 模式下按 fail closed 处理），内容没有发出
    pub const EGRESS_UNAVAILABLE: &str = "E_EGRESS_UNAVAILABLE";
    /// 外发路径没有登记外发绑定（audit 模式下的启动警告）
    pub const EGRESS_UNBOUND: &str = "W_EGRESS_UNBOUND";
    pub const LLM_HTTP: &str = "E_LLM_HTTP";
    pub const LLM_FORMAT: &str = "E_LLM_FORMAT";
    pub const LLM_FORMAT_RETRY: &str = "W_LLM_FORMAT_RETRY";
    pub const LLM_TIMEOUT: &str = "E_LLM_TIMEOUT";
    pub const LLM_CONTEXT: &str = "E_LLM_CONTEXT";
    pub const LLM_RATE_LIMITED: &str = "W_LLM_RATE_LIMITED";
    pub const LLM_TRUNCATED: &str = "E_LLM_TRUNCATED";
    pub const LLM_STREAM: &str = "E_LLM_STREAM";
    pub const LLM_BREAKER: &str = "E_LLM_BREAKER";
    pub const LLM_BUSY: &str = "E_LLM_BUSY";
    pub const LLM_SLOTS_MISMATCH: &str = "W_LLM_SLOTS_MISMATCH";
    pub const LLM_CONTEXT_TRIM: &str = "W_LLM_CONTEXT_TRIM";
    pub const LLM_RETRY: &str = "W_LLM_RETRY";
    // HTTP 请求准入（不代表调用者身份认证）
    pub const HTTP_HOST: &str = "E_HTTP_HOST";
    // 路由与执行组
    pub const ROUTE_NO_AGENT: &str = "E_ROUTE_NO_AGENT";
    pub const POOL_CONFIG: &str = "E_POOL_CONFIG";
    pub const POOL_MEMBER_MISSING: &str = "W_POOL_MEMBER_MISSING";
    pub const POOL_WAIT: &str = "W_POOL_WAIT";
    // agent 执行
    pub const AGENT_NOT_INSTALLED: &str = "E_AGENT_NOT_INSTALLED";
    /// 托管配置文件（agents.managed.toml）读不出来或格式错误（AG.2）
    pub const AGENT_MANAGED_INVALID: &str = "E_AGENT_MANAGED_INVALID";
    pub const AGENT_SPAWN: &str = "E_AGENT_SPAWN";
    pub const AGENT_TIMEOUT: &str = "E_AGENT_TIMEOUT";
    pub const AGENT_RUNTIME: &str = "E_AGENT_RUNTIME";
    pub const ACP_HANDSHAKE: &str = "E_ACP_HANDSHAKE";
    pub const ACP_RUNTIME: &str = "E_ACP_RUNTIME";
    pub const ACP_STOP: &str = "E_ACP_STOP";
    pub const REVIEW_FAILED: &str = "E_REVIEW_FAILED";
    /// 人工审核结论针对的 AI 审核版本已过期（R-20261119-M14）
    pub const REVIEW_STALE: &str = "E_REVIEW_STALE";
    pub const TASK_TIMEOUT: &str = "E_TASK_TIMEOUT";
    // agent 准入（E3）
    /// 准入协议步骤顺序不对（例如未澄清就打分）
    pub const ADMISSION_STATE: &str = "E_ADMISSION_STATE";
    /// 准入输入不合法（agent_id、能力维度、分数范围等）
    pub const ADMISSION_INVALID: &str = "E_ADMISSION_INVALID";
    /// agent 已被撤权或凭证代际已作废，结果不被接受
    pub const AGENT_REVOKED: &str = "E_AGENT_REVOKED";
    // 节点
    pub const NODE_UNREACHABLE: &str = "E_NODE_UNREACHABLE";
    pub const NODE_AUTH: &str = "E_NODE_AUTH";
    pub const NODE_PAIR: &str = "E_NODE_PAIR";
    pub const NODE_BUSY: &str = "E_NODE_BUSY";
    pub const NODE_PROTOCOL: &str = "E_NODE_PROTOCOL";
    pub const NODE_AGENT_NOT_FOUND: &str = "E_NODE_AGENT_NOT_FOUND";
    pub const NODE_OFFLINE: &str = "W_NODE_OFFLINE";
    pub const DISCOVERY: &str = "W_DISCOVERY";
    // 配置
    pub const CONFIG_UNKNOWN_KEY: &str = "W_CONFIG_UNKNOWN_KEY";
    // 存储
    pub const STORE_READ_SLOW: &str = "W_STORE_READ_SLOW";
}

/// AgentNexus 与节点之间的协议数据（HTTP + SSE）。
pub mod node {
    use serde::{Deserialize, Serialize};
    use ts_rs::TS;

    /// mDNS 服务类型
    pub const SERVICE_TYPE: &str = "_agentnexus._tcp.local.";
    /// 协议版本：不兼容的修改时加一
    pub const PROTOCOL_VERSION: u32 = 1;

    /// `GET /node/info`（无需认证）
    #[derive(Debug, Clone, Serialize, Deserialize, TS)]
    #[ts(export)]
    pub struct NodeInfo {
        pub node_id: String,
        pub name: String,
        pub version: String,
        pub protocol: u32,
        /// 操作系统，例如 "macos" / "linux" / "windows"
        pub os: String,
    }

    /// `POST /node/pair`
    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct PairRequest {
        pub code: String,
        pub client_name: String,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct PairResponse {
        pub token: String,
        pub node_id: String,
        pub name: String,
    }

    /// `POST /node/run`：在节点上执行任务，响应是 SSE 流（progress* → result | error）
    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct RunRequest {
        pub agent_id: String,
        pub task: crate::TaskSpec,
    }

    /// SSE `progress` 事件
    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct Progress {
        pub message: String,
    }

    /// 错误响应 / SSE `error` 事件
    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct NodeError {
        pub code: String,
        pub message: String,
    }
}

// ───────────────────────── 小工具函数 ─────────────────────────

/// 生成带前缀的 ID，例如 `task-3f2a...`
pub fn new_id(prefix: &str) -> String {
    format!("{prefix}-{}", uuid::Uuid::new_v4().simple())
}

/// 当前时间（RFC3339）
pub fn now() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

/// 本机名称（跨平台：调用系统的 `hostname` 命令），去掉 `.local` 后缀；失败时返回 "unknown"
pub fn hostname() -> String {
    std::process::Command::new("hostname")
        .output()
        .ok()
        .map(|o| {
            String::from_utf8_lossy(&o.stdout)
                .trim()
                .trim_end_matches(".local")
                .to_string()
        })
        .filter(|s| !s.is_empty())
        .or_else(|| std::env::var("COMPUTERNAME").ok())
        .unwrap_or_else(|| "unknown".into())
}

/// 按字符数截断（不会切坏中文字符）
pub fn truncate_chars(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max).collect();
        out.push('…');
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_roundtrip() {
        for s in ["CREATED", "NEEDS_HUMAN", "COMPLETED"] {
            assert_eq!(TaskStatus::parse(s).unwrap().as_str(), s);
        }
    }

    #[test]
    fn truncate_keeps_chinese_intact() {
        assert_eq!(truncate_chars("你好世界", 2), "你好…");
        assert_eq!(truncate_chars("abc", 5), "abc");
    }

    /// 回归：内层错误的 Display 已带错误码（如 `[E_LLM_HTTP] …`），外层再加同一个码会出现 `[E_X] [E_X] …`
    #[test]
    fn failed_code_does_not_repeat_a_code_already_in_message() {
        // 消息已经以同一个码开头：只保留一个前缀
        let r = TaskResult::failed_code("E_LLM_HTTP", "[E_LLM_HTTP] LLM 返回 HTTP 500");
        assert_eq!(r.errors, vec!["[E_LLM_HTTP] LLM 返回 HTTP 500".to_string()]);
        // 消息没有前缀：照常补上
        let r = TaskResult::failed_code("E_LLM_HTTP", "LLM 返回 HTTP 500");
        assert_eq!(r.errors, vec!["[E_LLM_HTTP] LLM 返回 HTTP 500".to_string()]);
        // 消息里的其他码不影响：不同的码仍然各自保留
        let r = TaskResult::failed_code("E_AGENT_RUNTIME", "[E_LLM_HTTP] LLM 返回 HTTP 500");
        assert_eq!(
            r.errors,
            vec!["[E_AGENT_RUNTIME] [E_LLM_HTTP] LLM 返回 HTTP 500".to_string()]
        );
    }
}

// T1 分流演示（#432）：本文件属 crates/**，触发 rust 作业全量（fmt/clippy/test）。
