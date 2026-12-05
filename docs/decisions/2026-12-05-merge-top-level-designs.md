# 顶层设计不另起文件：多 Agent 分工、@ 指名、模板来源、身份实施分期并入 DESIGN.md（D-82～D-86）

| 项目 | 内容 |
|---|---|
| 日期 | 2026-12-05 |
| 来源 | 用户确认（2026-12-05 对话）：用户指出“桌面模式的文档应该就是整个项目的 README，不应该另起一个目录，其他文档也是一样”；经澄清选定“并入系统全景”与“顶层概念类、根 README 过时”两项；随后回复“D-82～D-86 按建议” |
| 状态 | 有效 |
| 影响范围 | [DESIGN.md](../DESIGN.md) 第 0.2、7.8、9.6.1、9.7、13.2 节；[PLAN.md](../PLAN.md)「多 Agent 分工：缺口与分期」；删除 `docs/multi-agent-roles.md`、`docs/multi-agent-roles-identity-plan.md`、`docs/agent-mention-routing.md`、`docs/template-sourcing.md`；引用它们的代码注释、用例与决定 |
| 相关设计 | [DESIGN.md 第 0.5 节](../DESIGN.md#05-文档规则)（文档规则）；[决定 2026-12-05-desk-modes-design-and-approval](2026-12-05-desk-modes-design-and-approval.md)（同一原则先用于桌面模式，写入 DESIGN 第 0.7 节） |

**一句话结论**：属于整个系统结构的设计（不是某一个特性的设计）写在 DESIGN.md 的对应层里，不在 `docs/` 根下或 `docs/features/` 下另起文件；四份现有独立文件按层并入 DESIGN，内容不变，状态行改正。

## 背景

- DESIGN.md 第 0 节是系统全景，第 1～17 节是执行引擎各层的细节设计。2026-11-27 起，第 4 线把几份跨层的设计写成了 `docs/` 根下的独立文件：多 Agent 分工（`multi-agent-roles.md`）、身份认证实施方案（`multi-agent-roles-identity-plan.md`）、会话内 @ 指名（`agent-mention-routing.md`）、模板来源（`template-sourcing.md`）。
- 2026-12-05 第 0 线把桌面模式写成了 `docs/features/desk-modes/` 特性档案，用户指出这类顶层设计不该另起目录，应在项目总说明里；其他同类文档也一样。

## 问题

- 读者要拼几份文件才能看懂引擎各层怎么协作；独立文件的状态行无人维护：`agent-mention-routing.md`、`template-sourcing.md` 抬头仍写“方案稿（待用户批准）”，而 DESIGN 第 0.3 节记录两者已随 #625、#624 获批。
- 新设计继续另起文件，DESIGN 第 0 节的“系统全景”名不副实。

## 决策依据

1. 用户意见（2026-12-05）：见“来源”一栏。
2. 文档事实（master `74fea5d1`）：四份文件分别 98、67、73、82 行；它们的“上位文档”都指向 DESIGN 的某一节（第 5～9、9.6、13 节），内容是这些节的延伸，不是独立特性。
3. 文档事实：两份文件的状态行与 DESIGN 0.3 节不一致（见“问题”），说明独立文件容易与总表脱节。
4. 规则：[AGENTS.md](../../AGENTS.md)“修改范围”与 DESIGN 0.5 第 4 条要求第 1～17 节编号不改、不加新的大节，所以只加小节。

## 定了什么

| 编号 | 决定 |
|---|---|
| D-82 | `multi-agent-roles.md`：第 1 节（角色与部件对照）并入 DESIGN 0.2 节；第 2、3、4、6 节（交接数据、失败与回退、结果整合、与横切的边界）并入新的 **7.8 节**；第 5 节（缺口与分期）移入 PLAN.md「多 Agent 分工：缺口与分期」 |
| D-83 | `multi-agent-roles-identity-plan.md` 并入第 13 节“安全”的新 **13.2 节**“服务端身份与权限的实施分期” |
| D-84 | `agent-mention-routing.md` 并入第 9 节的新 **9.7 节**“指名专业 Agent 直接回答” |
| D-85 | `template-sourcing.md` 并入 9.6 节，作为 **9.6.1 节**“模板来源” |
| D-86 | 并入时改正状态行：9.7 节与 9.6.1 节标“有效”（#625、#624 获批）；13.2 节写明 S1～S3 已合并、仅剩 S4 |
| 原则 | 以后属于系统结构或某一层的设计，直接写在 DESIGN.md 对应节；只有可独立交付、有自己验收的产品特性才在 `docs/features/<id>/` 建档案（现有 conversation-memory、generative-ui、relos-knowledge 不动） |

内容逐段搬移，只改标题层级、节号引用和链接；各文件的变更记录随节保留，末尾加一行“并入”。

## 简单设计

| 原文件 | 新位置 |
|---|---|
| `multi-agent-roles.md` 第 1 节 | DESIGN 0.2 节“角色与部件对照”表 |
| `multi-agent-roles.md` 第 2、3、4、6 节 | DESIGN 7.8.1～7.8.4 节；变更记录 7.8.5 |
| `multi-agent-roles.md` 第 5 节 | PLAN.md「多 Agent 分工：缺口与分期」 |
| `multi-agent-roles-identity-plan.md` | DESIGN 13.2.1～13.2.6 节 |
| `agent-mention-routing.md` | DESIGN 9.7.1～9.7.6 节（接口约定在 9.7.4） |
| `template-sourcing.md` | DESIGN 9.6.1.1～9.6.1.6 节（发布快照规则在 9.6.1.2.1） |

## 没选什么

| 做法 | 为什么没选 |
|---|---|
| 留原文件，只在 DESIGN 加链接 | 用户明确不要另起文件；状态行已经与总表脱节 |
| 在 DESIGN 新增第 18 节放这些内容 | 违反“不加新的大节”规则；内容本来就属于第 7、9、13 节 |
| 留下只含跳转链接的空壳文件 | 多一个入口就多一处要维护；改用全仓链接替换 |
| 一并合并 `docs/features/` 下现有三份特性档案 | 它们是可独立交付的特性，有各自的需求与验收；用户只选了“顶层概念类” |

## 影响与后续

- 本 PR：DESIGN 第 0.2、0.3、0.6、7.8、9.6.1、9.7、13.2 节；PLAN；删除四个文件；改链接：代码注释 5 处（`crates/runtime/src/mention.rs`、`crates/server/tests/mention.rs`、`crates/runtime/tests/template_sourcing.rs`、`web/e2e/mention.spec.ts`、`web/src/components/ChatView.tsx`）、用例 7 个、证据 1 份、决定 4 份、`docs/mom/MOM_MCP_ALIGNMENT.md`。
- `docs/review/` 下的历史评审报告保留原文件名（历史记录，不改）。
- 第 4 线：这几节仍由第 4 线负责内容；改动直接改 DESIGN 对应节。已开知会单 #725。

## 出问题先看

- 找不到原文件：本文件“简单设计”表给出新位置。
- 用例或注释里的旧路径：`grep -rn 'multi-agent-roles\|agent-mention-routing\|template-sourcing.md' --include=*.rs --include=*.ts --include=*.yaml .` 应无结果。

## 变更记录

| 日期 | 变化 |
|---|---|
| 2026-12-05 | 新建；随 PR #724 合入；第 4 线知会单 #725 |
