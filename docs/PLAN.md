# AgentDeck 开发计划与 TodoList（AgentNexus 系列；原 AgentNexus MVP）

新增授权工作：统一 MCP 能力卡片与 General 轻量 Harness，设计见 [mcp/DESIGN.md](mcp/DESIGN.md)，分阶段验收与状态见 [mcp/PLAN.md](mcp/PLAN.md)。不改变下列已有里程碑进度。

新增授权工作：统一外发脱敏服务 dlp-egress（独立 MCP 工具），进度与待办见文末“DLP 外发脱敏”一节。不改变下列已有里程碑进度。

> 最后更新：2026-12-05（产品改名 AgentDeck、单人化、桌面模式等 2026-12-04 的决定见 [DESIGN.md 第 0 节](DESIGN.md#0-系统全景)；近期安排补 2026-12-04～05 的主线，见下节末尾）  
> 2026-11-24：头部日期补记；近期进度以“近期五线安排”与各特性计划为准，World Adapter M3-0～M3-5 已勾选；论文约束解除见 [decisions/2026-11-24-lift-paper-constraint.md](decisions/2026-11-24-lift-paper-constraint.md)）  
> 上一次：2026-11-05（M3 收尾：默认搜索 Exa，不合并来源、不缓存）
> 规则：按里程碑逐步推进；每完成一步更新本文件（勾选进度、做必要的最小调整），用户确认后再进入下一步。
> 新功能先写测试（TDD），测试冻结后只改业务代码；Python 部分覆盖率 ≥ 80%，通过 flake8。

## 近期五线安排

标题沿用旧称；研发线的数量和职责以[集成计划](INTEGRATION_PLAN.md)「研发线与近期汇合」表为准（2026-12-05 共 8 条：第 0～7 线）。按该表分工推进。**近期没有确定的工厂试点窗口**，优先交付真实桌面委派；DES 和第 5 线可并行。跨组责任和验收见[集成计划](INTEGRATION_PLAN.md)。

- [ ] 第 1、4 线：首页正常入口接入可靠受理。先验丢回执后按同一操作回读及重连，再验人工验收与结果回传。
- [ ] 第 2 线：独立复跑真实桌面委派和运营频道远程 DES 场景，分别记录合入基线、运行模式和证据。
- [ ] 第 3 线：沿用 M2-6 准出及 T-63 独立复验，维护远程 DES 基线；M3 桩数据已准出；M4 写须过 [WA_M4_TASKS](mom/WA_M4_TASKS.md) 准入（候选站 / 身份 / 只读浏览器前置）；下一步待授权 **M4-1 候选站只读**。
- [ ] 第 5 线：四阶段 5.1/5.2/5.3 全部完成（证据 `testing/evidence/convmem-s1-session-materials.md`、`convmem-s2a-personal-memory.md`、`convmem-s2b-style-gate.md`、`convmem-s3-findings-in-session.md`）；5.3b adoption 证据链补强完成（RT-UFND-06）；**5.4 组织范围 2026-11-24 用户拍板移交第 4 线**。S 系列（档案 §3 每轮上下文选材）：S4 判断路径极简清单完成（RT-JMAT-01～05，`testing/evidence/convmem-s4-judge-materials.md`，E0 对比回填 FT 记录）；S5-route 路由路径线索完成（RT-RMAT-01～03，`testing/evidence/convmem-s5-route-materials.md`）。S6-exec 执行路径完整块完成（RT-EXEC-01～04，`testing/evidence/convmem-s6-exec-materials.md`）。余：材料化评测集、E0 对比执行。分层细化 #346 开工（2026-11-26 宪章 v1.6）：档案 REQ-05～07 已登记（提出），用例与实现切片见[第 5 线计划](features/conversation-memory/PLAN.md)。

2026-12-04～05 新增的主线（进度以各 Issue 和特性计划为准，本表只列入口）：

- [ ] 第 1 线：桌面改为单人应用（去掉频道协作与共享范围，专业 Agent 主动意见发到私聊），#577；改名 AgentDeck 已合入（#702、#703）。
- [ ] 第 1 线（第 4 线配合）：会话图表与定制桌面 G0～G3，见 [features/generative-ui](features/generative-ui/README.md)；G1 图表卡片 #603，第 4 线配合单 #604 已关闭。
- [ ] 第 3 线（第 7 线配合）：MOM-MCP 接入，S1 Mock MES 作为模拟世界 #684（骨架 #701 已合入），S2 双 DES 轨迹对比 #685；见 [mom/MOM_MCP_ALIGNMENT.md](mom/MOM_MCP_ALIGNMENT.md)。首个真实站点（Odoo）待用户批准。
- [x] 第 0 线：桌面模式设计（[DESIGN.md 第 0.7 节](DESIGN.md#07-桌面模式)）与批准语义的契约修订（D-64·3），2026-12-05 用户批准（D-77～D-81）；契约待第 1、3、4 线会签（#715～#717）。
- [ ] 第 0 线：设计与实现分开的过渡期（D-62 P0）按 [决定 2026-12-04-line0-bridge-split](decisions/2026-12-04-line0-bridge-split.md) 执行；P1 试点的准入条件见该决定「D-62 分期」。

## 多 Agent 分工：缺口与分期

协作契约见 [DESIGN.md 第 7.8 节](DESIGN.md#78-多-agent-分工与协作)（原 `docs/multi-agent-roles.md` 第 5 节，2026-12-05 移入本计划）。负责线：第 4 线。

| 期 | 条目 | 验收锚点 | 依赖 |
|---|---|---|---|
| 已实现 | DESIGN 7.8.1、7.8.2 全部契约 + 7.8.3 规则 1～3 | 既有 RT 用例族（RT-ADM-15、RT-EXECMAT、RT-A2AEGR、RT-G2C、RT-RMAT、rt_tpl_*、RT-AGCAT、RT-ADAPPR 等） | — |
| P1 | Decision Harness 路由评测基线：`evals/routing*.jsonl` 固化 ≤200 条代表性回合（respond/delegate/follow_up/管理意图），FT 实验以通过率为验收 | PLAN「FT」；第 4/5 线共同验收 | 路由评测集格式（evals/ 已有 harness 雏形） |
| P1 | S-Agent 整合规则 4（跨任务聚合只读投影） | 新 RT 用例（聚合投影含逐条来源链接） | 任务事件查询 API |
| P2 | 服务端身份认证与权限实现（A7 + B1～B4 落地）：见 [DESIGN.md 13.2 节](DESIGN.md#132-服务端身份与权限的实施分期) | 契约第 6 节验收表 + 新增 A7 用例 | 身份方案批准 |
| P3 | 进程重启断点续跑（持久队列 + 检查点） | ai-desktop §6 Run 状态机验收 | 持久队列基建（跨线立项） |

## 0. 当前环境

| 项目 | 配置 |
|---|---|
| 所有 LLM 角色（前台判断 / 回复 / 汇总、路由、General、审查） | llama.cpp `127.0.0.1:8200`，Qwen3.8-35B-A3B Q4_K_M；**6 个槽位**（2026-11-05 评分时 `/slots` 为 0–5）。共享 262144 上下文池（`--kv-unified`），K/V 缓存 `q4_0` + `-fa on`。前台 slot 0~1，后台 slot 2~5，互不借用 |
| coding agent | pi（`~/.npm-global/bin/pi`），只用 8200 上的 35B；pi 的 `contextWindow` 已同步为 262144 |
| 9B（Qwen3.8-9B Q5_K_M） | **已下线**（2026-11-05，释放内存）；需要时通过 llama.cpp router 按请求唤起，不常驻 |
| 启动方式 | 8200 由 launchd 守护（2026-11-05 改）：`com.hermes.llama-35b` → `/Users/admin/tools/llama.cpp/llama-server-35b.sh`，开机自启 + 崩溃重启，日志 `~/temp/llama-server/launchd-35b.{out,err}.log`。此前是手工进程（`scripts/llama_server_35b.sh`，仅保留为前台调试入口），重启机器后 8200 会消失、pi 就失去 LLM |
| llama.cpp | `0.6.0-dev (commit 23b0202)`；**流式请求断开会取消生成，非流式不会**；槽位参数名 `id_slot`（2026-11-05 实测） |
| 后端 / 前端 | `agentnexus` 监听 8787；前端 `web/`（Vite + React） |
| 构建 | 所有 cargo 命令加 `CARGO_TARGET_DIR=target` |

## 1. 里程碑总览

| 里程碑 | 内容 | 状态 |
|---|---|---|
| M0 | 本地部署 + e2e 发现的 5 个问题 + 派发边界规则 | ✅ 完成 |
| M1 | 派发越用越聪明：纠错、dream 审查、skill | 1.1~1.6 已完成（2026-11-06 核实代码与测试） |
| M2 | 独立的网页搜索工具包（Python，MCP / CLI / 函数） | 2.1~2.8 完成 |
| pre-M3 | 稳定性加固：流式统一、槽位调度、上下文预算、前端 / 存储（已确认提前） | pre-M3.0 ~ .10 完成 |
| 设计评审 | 能力卡片与路由扩展（会话 / OCR / PPT·文档 / 画图；只出设计、等确认） | pre-M3 之后、M3 之前 |
| M3 | 搜索接入 General agent + 多方案 A/B | ✅ 完成。默认 Exa |
| M4 | 多问题消息逐条对应回答 | 待开始 |
| M5 | 9B vs 35B A/B（路由判断 + 最终回答） | 暂停：9B 已下线（2026-11-05），初步结果留档 |
| M6 | 复杂话题 e2e 综合评估 + 10 用户压测 | 待开始 |
| FT | 前台提速：关思考后用"先写理由 + 规则判风险 + 可疑时再思考"补回准确率 | FT.3 实验与错例分析、决策小模型评估已完成；FT.5（类别拆成两个是/否问题）已实现，待本机实验（2026-11-18）；决策记录见 `docs/DECISIONS.md` |
| INT | 业务内省：定时分析 MOM 数据 → 发送闸门 → 推送到主窗口 → 未读角标 → 运行时标注 | S0 已完成（2026-11-18）；见文末“业务内省（INT）”一节 |
| AG | 对话式接入 agent（发现 → 检测 → 确认 → 接入，以会话为主） | 设计基础已确认（2026-11-16），细节待细化；见下方"AG"一节 |

顺序：M0 → M2 → pre-M3 → M3 已完成。M1 已完成（1.1~1.6）。下一步 M4（4.3 等确认），然后 M6。M5 暂停。
M6 依赖 M3、M4、pre-M3 完成；M5 暂停，需要时再按请求唤起 9B 复测。

---

## M0 已完成（2026-11-04）

- [x] 本地部署，接入 8200 本地模型，跑通端到端
- [x] 问题 1：失败交付消息说明真实原因（`composer.rs` 带上进程输出末尾，材料里看不出原因就说未知）
- [x] 问题 2：coding 的 git diff 只包含本次任务的改动（`util.rs` 用临时索引在任务前做快照，不动真实索引）
- [x] 问题 3：前端渲染 Markdown（react-markdown + remark-gfm，不渲染原始 HTML，避免 XSS）
- [x] 问题 4：前台不夸大能力（回答提示词列出真实能力，没有的能力明确说没有）
- [x] 问题 5：coding 使用本地模型（`CodingConfig` 支持 id / name / agent_type，接入 pi）
- [x] 第 1 层边界规则：网页（HTML/CSS/JS）、脚本、程序等代码产物 → coding；Markdown / 纯文本文档 → general；前台不自行指定保存位置
  - 评测集新增 E2 组 5 条边界样本（`art-01`~`art-05`），共 95 条
  - 35B 边界子集 29 条：角色 100%，动作 96.6%，整体 89.7%
  - 真实接口验证：瀑布式开发 HTML 网页 → coding（pi）生成 693 行页面，审查通过
- [x] 35B 全量路由基线（改边界规则前的提示词，90 条）：整体 88.9%，动作 95.6%，角色 96.1%，类别 95.8%，判断延迟 P50 4.9s / P95 27.0s

---

## M1 派发越用越聪明

现状（2026-11-06 核实）：派发仍全靠 LLM 判断（Turn Controller → Router → Policy），没有正则。纠错表、相似经验检索、导出草稿、dream 审查、skill 都已在 master 落地（1.1~1.6），各项的代码位置和测试见下。1.3 的最后一步「把草稿合入 `evals/make_dataset.py`」仍是人工操作，代码没有自动合并。

设计约束：dream 和 skill 都不自动改线上提示词或评测集。产出是草稿，人工确认后才进入 `evals/routing.jsonl` 或技能文件。

- [x] **1.1 纠错反馈**
  - 前端任务卡片加「派错了」，可选正确角色 / 动作和一句说明
  - 表 `routing_feedback`：消息 id、原动作、原角色、正确动作、正确角色、说明、时间。新库建表即可，不改已有表
  - API：`POST /api/feedback`，返回 `{status, data, message}`，非法参数拒绝
  - 测试：存取、未知动作或角色拒绝
  - 存储、`POST /api/feedback` 和任务卡片「派错了」已落地。未知动作返回 400，正文是 `{status, data, message}`。按钮只出现在能对上用户消息的任务上，原动作记为 delegate
- [x] **1.2 相似经验检索（few-shot）**
  - 判断前按消息原文的字符二元组重合度取最多 5 条，拼进 Turn / Router 提示词
  - 没有重合时不追加这一节，提示词与没有纠错时相同
  - 测试：`similar_feedback_ranks_by_overlap`、`empty_corrections_leave_the_prompt_unchanged`
- [x] **1.3 纠错进入回归集**
  - `an-eval --export-feedback <库> <草稿>` 写出评测行。目标文件名是 `routing.jsonl` 时拒绝
  - 确认后改 `evals/make_dataset.py` 再生成评测集。改提示词后用 `an-eval` 对比基线
- [x] **1.4 dream 模式**
  - `an-eval --dream [logs 目录] [日期]` 跑一次就退出。读当天 `logs/agentnexus.jsonl.<日期>` 里带 `task_id` 的失败行
  - 草稿写到 `.tmp/dream/draft.md`：失败的 `task_id`，以及技能文本是否写明空结果、日期、不要编造。不调用模型，因此不占用 35B 槽位
  - 没有失败行时不创建草稿。不改 `evals/routing.jsonl`，不改 `SKILL.md`
  - 测试：`no_log_does_not_write_a_draft`、`failed_route_draft_names_the_task_and_leaves_the_dataset`
- [x] **1.5 skill**（原独立 Skill 节。S.1 已完成）
  - [x] 技能文本与当前命令对齐：默认 Exa，日期写进关键词，空结果换说法，不自动换源，不写 Python
  - [x] 安装说明在 `tools/websearch/README.md` 的 `pi --skill`。不改用户本机 pi 配置
  - [x] `shipped_skill_forbids_empty_stale_and_made_up_sources`：空结果、旧页面、编造来源都在 `SKILL.md` 里被禁止
- [x] **1.6 验收**：`ten_corrections_fix_similar_messages`。10 条概念题在纠正前全部被派到后台（0/10），写入「应直接回答」后，相似消息 10/10 直接回答。用的是假模型，它只在提示词出现纠正时改判。没有把 dream 草稿并进评测集

---

## M2 网页搜索工具包（独立 Python 包）

决策（已确认）：Python 包，同时提供 MCP server、CLI、Python 函数；任何 agent 都能调；以后可独立成项目。

- 位置：`tools/websearch/`（独立 `pyproject.toml`，uv + venv，Python 3.13.2）
- 依赖（已确认）：核心 `ddgs` + `httpx`（lxml 随 ddgs 安装）；可选 `[extract]` trafilatura、`[mcp]` mcp
- 测试放 `tools/websearch/tests/test_*.py`，网络调用全部可 mock
- 步骤与 `tools/websearch/DESIGN.md` 第 6 节一致

- [x] **2.1 需求与接口文档**：`search(query, max_results) -> list[Result]`、`fetch(url, max_chars) -> Page`；统一错误结构
  - 已定稿：`tools/websearch/DESIGN.md` 第二版
    - 包名 agent-websearch；核心依赖只有 ddgs + httpx，trafilatura / mcp 为可选安装
    - 抓取顺序可配置，默认本机优先
    - 新增 `search_and_fetch` 一次调用（每页 3000 字，并发抓取）；`fetch` 默认 8000 字
- [x] **2.2 包骨架**：`pyproject.toml`（核心依赖 + `[extract]` / `[mcp]` 可选）、uv venv（`.python-version` 固定 3.13.2）、`.flake8`；models / errors / settings
  - 39 个测试通过，覆盖率 100%，flake8 通过（2026-11-05）
- [x] **2.3 URL 校验 + 正文提取**：`url_guard`（只允许 http/https，拒绝内网地址）；`extract`（lxml 内置实现，trafilatura 可选）
- [x] **2.4 抓取管线**：`fetch_local` + `fetch_jina` + 按 `WEBSEARCH_FETCH_ORDER` 依次尝试的 `api.fetch`
- [x] **2.5 搜索**：provider 接口 + DDG 子进程实现（硬超时 30s）+ `api.search` + `api.search_and_fetch`（并发抓取）
  - 实测发现：`ddgs` 对同一查询会随机报"无结果"/限流 → 子进程内对此自动重试最多 3 次
  - 12 个查询实测 11 个有结果，平均 3.5s，最慢 8.3s。和 Exa / Parallel 的对比见 M3.3，结论见 M3.4
- [x] **2.6 入口**：CLI（`websearch search-fetch / search / fetch`，统一 JSON 输出）+ MCP server（`web_search_and_fetch` / `web_search` / `web_fetch`）
  - MCP 用 `mcp` 2.x（`MCPServer`，不是旧版 FastMCP）；已用真实 stdio 协议验证握手、列工具、调用
- [x] **2.7 验收**：299 个单元测试、覆盖率 97%、flake8 通过；11 个 live 测试联网通过；README；pi 用 skill（`tools/websearch/skills/websearch`）、MCP agent 用 `websearch-mcp`
- [x] **2.7a 对齐 pi 的 brave-search skill（2026-11-05）**
  - 核查：pi 本身没有内置联网；官方 `badlogic/pi-skills` 的 `brave-search` 需要 `BRAVE_API_KEY`（无 key 直接退出）；本机没装它，会话记录里 89 个会话从未调用过搜索工具。用户看到的"免费搜索"来源未查明，待用户提供截图 / 工具名
  - 正文提取对比（`.tmp/ref/cmp_extract.py`，9 个可抓取页面）：大体持平；HN、阮一峰博客我更好（pi 输出被破坏的表格 / 只拿到 105 字），GitHub / Hugging Face 我带少量导航噪声
  - 修复缺陷：无 `<article>/<main>` 的 Sphinx 类文档站只提到一个小节（docs.python.org 9946 字 → 52960 字）：`role="main"`、`itemprop="articleBody"` 也作为语义候选；新增 2 个测试，301 个测试通过，flake8 通过
  - 已确认只用 ddgs，不加 Brave provider。`freshness` / `region` 在 M3.5 决定不做，日期写进查询
- [x] **2.8 第二个搜索来源：Exa**（2026-11-05）
  - 你给的 `DDGS` + `r.jina.ai` 写法，包里已经是这条管线：`search` 只拿 URL，`search_and_fetch` 再抓正文（默认本机优先，失败用 Jina，合并调用每页 3000 字）。没有把查询词打到 stdout
  - Exa 用托管 MCP `https://mcp.exa.ai/mcp` 的 `web_search_exa`，无 key。`ExaProvider` 只解析标题 / URL / Highlights，正文仍走上面的抓取管线。默认就是 Exa；`WEBSEARCH_PROVIDER=ddg` 或 `--provider ddg` 改回 DuckDuckGo。Exa 失败不自动换源。请求带上托管接口要求的 `objective`（与 query 相同）
  - 实测这次调用返回 200，能解析出 URL。单元测试覆盖解析、截断条数、坏 URL、超时、HTTP 错误、MCP 错误。311 个测试通过，flake8 通过
  - 豆包搜索不做无 key 来源：火山引擎接口要 `Authorization: Bearer`，每月有免费次数，但是账号密钥。等有 key 再加 provider，密钥只走环境变量
  - pi 仍没有内置免费搜索（2.7a）。效果对比已在 M3.3 完成，默认见 M3.4

## pre-M3 稳定性加固（原 M7，2026-11-05 确认提前到 M3 之前）

依据：2026-11-05 代码核查 + 实测。M3 会把网页正文（每次约 1 万字）塞进 General 的上下文，M6 要 10 用户并发，
所以必须先修，否则 M3 / M6 的结论会被"系统自己放大的负载"污染。

### 已确认的决定（2026-11-05）
1. 提前到 M3 之前，命名 pre-M3。
2. **所有 LLM 调用统一用流式**（SSE）；**Server 侧（推理服务）和 Client 侧（AgentNexus）优化都要做**；**每一步都加埋点**，方便排查。
3. **35B 开槽位；9B 不再部署**（释放内存，需要时通过 router 按请求唤起）。
   ~~5 个槽位：前台 slot 0、后台 slot 1~4~~ → **2026-11-05 改为 6 个槽位：前台 slot 0~1、后台 slot 2~5**，前台和后台互不借用（`borrow_idle = false`，用户要求"尽量不要借用"）。
4. 同第 3 条：前台判断 / 回复 / 汇总都回到 35B 的前台槽位（0~1），不再用 9B。
5. **后端与路由做成配置项**：以后任务 agent 可能用云端模型，本地模型只开 2~4 个槽位专门做 conversation；槽位、并发、限速、角色路由都由配置决定（设计见下文"后端与调度配置化"）。

### 实测事实（用 `scripts/probe_llama_slots.py`、`scripts/probe_llama_cancel.py` 可复测）
- **上下文**：`n_slots=5, n_ctx_slot=262144, kv_unified=true`；每个槽位 `n_ctx` 都显示 262144，实际是 5 个槽位**共享**同一个 262144 的池子。
- **断连取消**（llama.cpp `0.6.0-dev` commit `23b0202`）：流式断开后 0.2~0.3s 槽位空闲；**非流式断开后继续生成**（20s 内 129→607、14→569、107→627 个 token）。→ 必须统一流式。
- **指定槽位**：
  - 请求参数名是 **`id_slot`**，不是 `slot_id`（`slot_id` 被忽略）。`id_slot=0/3/4` 都精确落到对应槽位。
  - **不指定时落到哪个槽位无法保证**（6 次都落到槽位 4）；槽位忙时也可能落到 slot 0。所以"后台传 None"**不能**保护前台槽位，后台请求也必须显式指定后台槽位。
  - **指定的槽位被占时，请求会一直排队**，即使别的槽位空闲（`id_slot=0` 被占时短请求 15s 内无首 token；`id_slot=1` 只要 0.43s）。
    → "前台槽位绝不排队"只在同时的前台请求数不超过前台槽位数时成立；超过就必须由客户端调度器分配空闲槽位或排队（见 pre-M3.3）。前台开 2 个槽位，可同时处理 2 个用户的判断 / 回复。
- **pi 可以固定槽位**：pi 有 `before_provider_request` 扩展钩子，可以改请求体；AgentNexus 启动 pi 时通过环境变量传槽位，扩展把它写进 `id_slot`。
- **SQLite**：单条 `INSERT` `synchronous=FULL` 0.040ms（约 2.5 万条/s）、`NORMAL` 0.016ms、批量 100 条 0.003ms，写入本身不是瓶颈。
- **9B**（已下线，留档）：生成约 23 token/s，低于 35B-A3B（MoE 只激活约 3B）。

### 高风险项核查结论
| 编号 | 结论 | 代码证据 |
|---|---|---|
| H1 | 属实 | `LlmClient` 没有并发限制 / 优先级；General 4 路 + Reviewer 4 路 + pi + Router 同时打 35B，llama.cpp 内部先来先服务 |
| H2 | 属实 | 历史按**条数**（12 条）而非总量；每条原文进 `decide_turn` / `generate_reply`；用户长粘贴原样进提示词；General 工具返回完整追加；服务端 400（超上下文）时 `chat_json` 原样重试 3 次 |
| H3 | 属实且更糟 | `complete()` 非流式，180s 总超时覆盖"排队 + 生成"；任何错误立即重试无退避，最坏 3×180=540s/轮；超时断开后服务端不取消（实测）→ 旧请求还占槽位，负载翻倍；不看 `finish_reason`，被 `max_tokens` 截断当"格式错误"并把截断内容拼回提示词 |
| H4 | 部分成立，降为中 | 写入开销很小；真风险是 `Bus::publish` 同步函数在 async 任务里持 `std::sync::Mutex` 的唯一连接，`list_tasks`（200 行含结果）/ `list_events` 等读取共用这把锁；coding agent 对 pi 每一行输出写一次库；未设 `busy_timeout` / `synchronous` |
| H5 | 属实 | 每个非 delta 事件 `eventTick++` → 展开的任务卡片、诊断页、路由日志页各重取一次（诊断还请求一次模型服务）；每个流式片段让 `ChatView` 整体重渲染且无 `memo`；`/api/health` 每 10s 每个浏览器请求一次模型服务；`web` 没有测试框架 |
| 新发现 | 属实 | `/api/health` 与诊断只检查 `[llm].base_url`，不会逐端点检查 |

### 埋点规范（所有步骤共用，统一 tracing 事件 + 错误码，诊断页可按错误码统计）
- `llm.call`（每次调用一条）：`req_id, role, priority, schema, backend, model, base_url, slot_id, attempt, queue_wait_ms, ttft_ms, total_ms, prompt_tokens, completion_tokens, finish_reason, outcome`
  - `outcome` ∈ `ok | timeout_first_token | timeout_idle | cancelled | ctx_exceeded | http_4xx | http_5xx | unreachable | format | truncated | breaker_open`
- `llm.slot_acquire`（云端后端为并发许可）：`req_id, backend, priority, want_slot, got_slot, wait_ms, stolen(前台借用后台槽位), queue_depth`；`llm.slot_release`：`held_ms`
- `llm.context_trim`：`req_id, role, tokens_before, tokens_after, dropped_messages, truncated_messages`
- `llm.ratelimit`：`backend, reason(rpm/tpm/429), wait_ms, retry_after_ms`
- `llm.breaker`：`state(open/half_open/closed), consecutive_failures`
- `llm.retry`：`req_id, attempt, reason, backoff_ms`
- `store.event_batch`：`size, flush_ms, queue_len`；`store.read_slow`：`op, ms`（> 50ms）
- 前端：`ui.refresh` 计数（按类型、被节流丢弃数），开发模式下显示在诊断页
- 诊断接口新增：每个 base_url 的连通性、`/slots` 快照（忙碌槽位、各槽位已生成数）、`/metrics` 摘要（处理中 / 排队请求数、生成速度）、最近 N 次 `llm.call` 的 P50/P95、按 `outcome` 的计数
- 新增错误码放在 `an_core::codes`；日志里不打印提示词全文和密钥，只打印长度和截断后的前 200 字（失败时）

### 后端与调度配置化（设计，2026-11-05 确认）

目标：同一套代码支持三种部署，只改配置：

| 部署方式 | 前台（conversation / reply / router / 汇总） | 任务（general / reviewer / coding） |
|---|---|---|
| A 全本地（现状） | 本地 35B，slot 0~1（`interactive_slots=[0,1]`） | 本地 35B，slot 2~5（`background_slots=[2,3,4,5]`），前后台互不借用 |
| B 本地前台 + 云端任务 | 本地模型开 2~4 个槽位，**全部**给前台（`interactive_slots` 取全部槽位，没有后台槽位） | 云端模型，用并发上限 + 速率限制，没有槽位概念 |
| C 混合 | 本地 | 部分角色云端、部分本地（如 coding 用本地 pi，general 用云端） |

核心抽象：**后端（backend）= 一个推理服务 + 它的限流方式**；**路由（routing）= 角色 → 后端名**。
调度器只认后端配置，不关心是本地还是云端；`id_slot` 只对 `kind = "llama_cpp"` 的后端发送。

```toml
# ── 后端：可以定义多个，名字自取 ──
[backends.local]
kind = "llama_cpp"                 # llama_cpp：有槽位，支持 /slots、/metrics、id_slot；openai：通用 OpenAI 兼容接口（云端）
base_url = "http://127.0.0.1:8200/v1"
model = "./qwen3.8-35b-a3b/Qwen3.8-35B-A3B-Q4_K_M.gguf"
slots = 6                          # llama_cpp 才有：槽位编号 0..slots-1，必须和 llama-server 的 -np 一致（启动时用 /props 校验）
interactive_slots = [0, 1]         # 前台使用的槽位
background_slots = [2, 3, 4, 5]    # 后台只能用这些槽位；部署 B 里写 []，表示这个后端不接后台角色
borrow_idle = false                # 默认不借用；设为 true 时前台槽位全忙可借用空闲的后台槽位（后台永远不借用前台槽位）
context_tokens = 0                 # 0 = 启动时从 /props 读取；云端写模型的上限
structured_mode = "json_schema"
extra_body = {}                    # 附加到每个请求体的字段，例如 {chat_template_kwargs = {enable_thinking = false}}

[backends.cloud]
kind = "openai"
base_url = "https://api.example.com/v1"
model = "some-cloud-model"
api_key_env = "CLOUD_LLM_API_KEY"  # 密钥只从环境变量读取，配置文件里不写；日志、诊断都不打印
max_inflight = 8                   # 客户端并发上限（没有槽位概念时用它）
reserved_interactive = 1           # 其中预留给前台的许可数（该后端同时接前台和后台角色时才有意义）
rpm = 60                           # 每分钟请求数上限（令牌桶），0 = 不限
tpm = 0                            # 每分钟 token 上限，0 = 不限
context_tokens = 128000

# 每个后端都可以单独设置超时（不写则用默认）
# connect_secs = 5, first_token_secs = 60, idle_secs = 60, total_secs = 600

# ── 路由：角色 → 后端名 ──
[routing]
conversation = "local"
reply = "local"
router = "local"
general = "local"                  # 部署 B 改成 "cloud"
reviewer = "local"
```

规则：
- **向后兼容**：没有 `[backends]` 时，用现有 `[llm]` 合成名为 `default` 的后端，`[models]`（模型名）继续生效，旧 `config.toml` 不用改。`[models.base_urls]` 视为旧写法，继续支持。
- **启动时校验并给出明确的错误**：路由引用了不存在的后端；槽位列表越界或重复；后台角色路由到 `background_slots = []` 的后端；`slots` 与服务端实际槽位数不一致；`api_key_env` 指向的环境变量未设置。启动日志打印"每个角色 → 后端 / 模型 / 限流方式"（不含密钥）。
- **云端后端的调度**：没有 `id_slot`，用 `max_inflight` + `reserved_interactive` + `rpm/tpm` 令牌桶；遇到 429 按 `Retry-After` 退避，并记 `llm.ratelimit` 埋点；前台优先拿许可，后台排队。
- **本地后端的调度**：槽位调度（见 pre-M3.3）。
- **上下文预算按后端分别计算**（`context_tokens`），云端大上下文和本地小上下文可以共存。
- **取消语义**：统一流式后，云端和本地都靠"断开连接"取消；云端是否因此停止计费取决于供应商，埋点里记录取消次数方便对账。
- **pi（coding agent）**：pi 用的模型在 `~/.pi/agent/models.json` 里，不在本配置里。coding agent 配置新增可选项 `backend = "local"`：指向 `llama_cpp` 后端时，AgentNexus 为每个任务申请后台槽位租约、通过 `AN_LLM_SLOT` 传给 pi 的扩展；pi 用云端模型时不申请租约，只靠 `max_concurrent` 限制并发。
- **本地服务端配合**：部署 B 时 `scripts/llama_server_35b.sh` 用 `SLOTS=2~4`、较小的 `CTX`（例如 `CTX=65536~131072`）启动，可以省出大量 KV 内存；`slots` 配置必须同步修改。
- **暂不做**（需要时再加）：云端不可用时自动回退到本地（`fallback`）、按成本自动选后端。

### 能力扩展约束（2026-11-05 用户补充；pre-M3 各步骤设计时要留好口子，不在 pre-M3 里实现）

**部署 B 的边界（已确认）**
- `general` / `reviewer` = 本项目自带的"LLM + harness"执行者，走 AgentNexus 的 `[backends]`（可以是云端 `openai` 后端）。
- `coding` = 外部 coding agent（pi-dev / opencode / zcode / codex 等），通过连接器（现有 `AcpAgent` / `CodingAgent` 适配）接入；它们用哪个云端模型由它们自己的配置决定（如 pi 的 `models.json`），AgentNexus 只做并发限制（租约），不接管模型。

**未来要接入的能力**：会话、OCR、做 PPT / 文档、画图等。pre-M3 要避免把它们堵死：
1. **调度按后端、不按角色**：`BackendScheduler` / 租约 / 熔断 / 统计都以 `Backend` 为单位，角色只是"路由到哪个后端"的一层映射。新增能力（如 `ocr`、`image`）只是新增后端 + 路由项，不改调度器。
2. **角色集合目前是封闭枚举（`LlmRole`）**：能力扩展时改成"能力名（字符串）→ 后端"，`[routing]` 允许任意能力名；`Priority` 由能力卡片声明，不写死在枚举里（到那时再改，现在不动）。
3. **能力卡片（Capability Card，后续设计）**：每个 agent / tool 声明 `id`、`kind`（llm_agent / external_agent / tool）、输入输出类型（文本 / 图片 / 文件）、风险等级、优先级、并发上限、产物类型；`router` 的候选列表、`conversation` 的工具清单都从卡片生成，而不是写在 prompt 里。现有 `AgentCard` 和 `ToolRegistry::infos()` 是雏形，后续统一。
4. **conversation / router 能力扩展**：Turn 决策 schema 里的动作和 `required_tools` 来自卡片；新增能力不改 prompt 模板、不改 schema 结构，只加卡片。M4 改 Turn schema 时一并考虑。
5. 多模态后端（OCR / 画图）的调用形态与 chat completion 不同（图片输入输出、异步任务），所以 `LlmClient` 只管文本对话；其他能力用各自的客户端，但共用 `BackendScheduler`（槽位 / 并发 / 限速）与埋点规范。

→ 在 pre-M3 之后、M3 之前增加一个"能力卡片与路由扩展"的**设计评审**（只出设计文档、等你确认，不写代码）。

### 步骤（每步独立可验收，TDD；先止血、再限流、最后前端）

- [x] **pre-M3.0 基础设施调整**（2026-11-05 完成）
  - 35B：`scripts/llama_server_35b.sh` 启动，`-np 5 -c 262144 --kv-unified`，K/V 缓存 `q4_0` + `-fa on`，`--cache-ram 8192`，`--metrics`；验证 5 个槽位、`n_ctx=262144`、`/metrics` 可用
  - 9B 下线，空闲内存约 28.5GB → 35B 加载后约 24GB；`config.toml` 撤销 conversation 指向 9B
  - 代码里"按角色配置 `base_urls`"保留（以后接别的服务仍可用），目前不使用
  - 探测脚本：`scripts/probe_llama_slots.py`、`scripts/probe_llama_cancel.py`（升级 llama.cpp 后要重跑）
- [x] **pre-M3.1 后端与路由配置化（先做，后面的步骤都读这份配置）**（2026-11-05 完成）
  - 实现：`crates/llm/src/backend.rs`（`BackendConfig` / `validate` / `effective_slots` / `accepts_background`）、`crates/runtime/src/backends.rs`（`Backends::build`、`LlmRole`、`RoleBinding`、`log_bindings`）；`Runtime` 用 `backends.client(role)` 取客户端；`LlmClient` 增加 `backend / role / priority`（调度和埋点要用）
  - 默认值：`slots` 已填、两个槽位列表都不写时，`slots=1` 前后台共用槽位 0，否则前台 `[0]`、后台其余；`reply` 路由不写则跟 `conversation`
  - 限制：写了 `[backends]` 就不能再写 `[models.base_urls]`（报错，说明改用哪种写法）；`/props` 校验槽位数需要异步请求，**挪到 pre-M3.6**
  - 本机 `config.toml` 已迁移为方案 A；`config.example.toml` 含方案 A / B 示例（注释）
  - 测试：`an-llm` 6 个、`an-runtime::backends` 14 个（旧配置兼容、A / B / C、非法组合、环境变量缺失、未知字段）
  - 在 `AppConfig` 增加 `[backends.<名字>]` 与 `[routing]`（schema 见上文"后端与调度配置化"）；`runtime` 装配时按角色查路由、取后端配置，构建 `LlmClient`
  - **兼容旧配置**：没有 `[backends]` 时用 `[llm]` 合成 `default` 后端，`[models]`、`[models.base_urls]` 继续生效；现有 `config.toml` 不改也能跑，行为不变
  - `api_key_env` 只读环境变量，配置文件和日志都不出现密钥
  - 启动校验（错误信息要说明改哪一项）：路由引用不存在的后端、槽位越界 / 重复、后台角色指向没有后台槽位的后端、环境变量缺失；`llama_cpp` 后端启动时用 `/props` 校验 `slots`
  - 埋点：启动时一条 `config.backends` 事件，列出每个角色 → 后端 / 模型 / 限流方式（不含密钥）
  - 测试：解析、旧配置兼容（现有示例与 e2e 配置不变）、三种部署示例（A / B / C）各一份 fixture 能解析、非法组合报错、环境变量缺失、示例配置无未知字段
- [x] **pre-M3.2 H3：流式统一 + 超时 / 重试重构（先做，它放大其它问题）**（2026-11-05 完成）
  - 实现：`crates/llm/src/error.rs`（错误分类 `ErrorKind` / `LlmError`、上下文错误识别、`Retry-After`）、`policy.rs`（`Timeouts`、`backoff_delay`、`Breaker`、`Stats` 环形缓冲）、`lib.rs`（`stream_once` / `call_once` / `run`、`chat` / `chat_stream` / `chat_json` 全部走流式）；`Backend` 带共享的熔断器和统计；新增错误码 `E_LLM_TIMEOUT / CONTEXT / TRUNCATED / STREAM / BREAKER`、`W_LLM_RATE_LIMITED / RETRY`（已写入 DESIGN.md 错误码表）
  - 默认值：连接 5s、首 token 120s、token 间隔 60s、总时长 `[llm].timeout_secs`；前台调用期限 60s（含重试，只约束"等响应开始"，不截断正在生成的长回复），后台不限；均可在 `[backends.*]` 覆盖（`connect_secs / first_token_secs / idle_secs / total_secs / deadline_secs`）
  - 重试：只对连接失败 / 超时 / 429 / 5xx / 流中断重试；前台最多 1 次、后台 `max_retries` 次；指数退避 0.5s→8s ±25% 抖动，遵守 `Retry-After`；已向用户推送过文本的流式调用不再重试；网络重试**不再占用格式重试次数**（最坏耗时从 3×180s 降到前台 ≤ 60s 期限内）
  - 截断：`finish_reason=length` 不当格式错误、不把半截内容拼回；`chat_json` 放大一次 `max_tokens`（×2，上限 16384），仍不行返回 `E_LLM_TRUNCATED`；普通对话保留已生成文本
  - 熔断：连续 3 次后端故障（连接 / 超时 / 5xx / 流中断）熔断 10s，期间快速失败 `E_LLM_BREAKER`；到期放行试探
  - 其他：SSE 按字节切行（修复多字节字符被分包截断）；`reasoning_content` 计入"仍在生成"；请求带 `stream_options.include_usage` 取 token 用量；`extra_body` 合并进请求体（不能覆盖 model / messages / stream）；`StructuredError` 新增 `code`，`general` 失败码不再固定为 `E_LLM_FORMAT`
  - 埋点：`llm.call`（含 `req_id / role / priority / schema / backend / model / attempt / retry / ttft_ms / total_ms / prompt_tokens / completion_tokens / finish_reason / outcome`；放弃的调用记 `cancelled`）、`llm.retry`、`llm.breaker`、`llm.truncated_retry`；`slot_id` / `queue_wait_ms` 在 pre-M3.3 加入
  - 验证：`an-llm` 单元 22 + mock 服务集成测试 20（卡死 / 慢首 token / idle 卡住 / 429 / 400 超上下文 / 5xx / 流中断 / 总时长 / 期限 / 取消后服务端看到断开 / 熔断 / 截断 / 格式反馈）；真实 35B 上 `an-eval --limit 12` 全部通过（P50 约 1.2s）；真实 SSE 形态已核对（`reasoning_content`、末尾 `usage`）
  - 原计划条目（供对照）：
  - `complete()` 与 `chat_json` 内部统一走流式（SSE 累积）：断开即取消；超时拆成**连接 5s、首 token 等待（排队）、token 间隔 60s**，另设总时长上限
  - 读取 `finish_reason`：`length` 不当格式错误，不把截断内容拼回；最多放大一次 `max_tokens`，仍不行报"输出过长"
  - 错误分类：超上下文（400）→ 不盲重试（交给 pre-M3.4 缩减后重试 1 次）；超时 / 429 / 5xx / 连接拒绝 → 指数退避 + 抖动，交互类最多重试 1 次；格式错误 → 保持现有反馈重试
  - 每轮对话设总期限（交互类默认 60s），重试预算跟着总期限走；熔断：连续失败后快速失败 10s
  - 埋点：`llm.call`、`llm.retry`、`llm.breaker`
  - 测试（mock 服务）：卡死 / 慢首 token / 429 / 400 / 截断输出 / 断开后服务端看到取消；断言"超时后不会立即再发请求"、总耗时 ≤ 期限
- [x] **pre-M3.3 H1：后端调度器 `BackendScheduler`（放 `an-llm`，所有调用统一经过它；按后端配置做槽位 / 并发 / 限速）**（2026-11-05 完成）
  - 实现：`crates/llm/src/scheduler.rs`（`Scheduler` / `Lease` / `Who` / `SchedSnapshot`，每个 `Backend` 一个，`call_once` 在发请求前申请、结束或被取消时归还）、`tokens.rs`（粗估 token，限流和 pre-M3.4 共用）、`crates/runtime/src/conv_lock.rs`（会话级串行，先来先得，用完清理；`handle_message` 入口加锁，排队 ≥200ms 记 `conversation.queued`）
  - 行为：前台只用前台槽位、后台只用后台槽位；`borrow_idle` 默认关；同优先级先来先得，后台在有前台排队时让路；等待有期限（`queue_secs`，默认前台 30s / 后台 600s，并受调用期限约束），超时返回 `E_LLM_BUSY`，**不发请求**（避免落到别的槽位上死等）；排队中被取消会退出队伍；`id_slot` 只发给 `llama_cpp` 后端
  - 云端：`max_inflight` + `reserved_interactive`（后台最多占 max−reserved）、`rpm` / `tpm` 令牌桶（tpm 用响应里的真实用量修正）、429 后整个后端按 `Retry-After` 暂停（`llm.ratelimit`）
  - 埋点：`llm.slot_acquire`（等待 ≥100ms 或借用时 info，否则 debug）、`llm.slot_release`、`llm.call` 新增 `slot_id / queue_wait_ms`；`Scheduler::snapshot()` 给诊断页用（pre-M3.6 接入）
  - 验证：`scheduler` 单元 13 个（前台只拿前台槽位、借用开关、后台不拿前台槽位、先来先得 + 取消退队、10 并发前台峰值 = 2、云端预留 / 前台优先 / 不限 / rpm / 429 暂停 / 桶算术）、客户端集成 5 个（`id_slot` 落点、并发后台各用不同槽位且第 4 个排队、忙时不发请求、取消归还、429 暂停）、会话锁 3 个；**真实 35B（`-np 6`）**：1 前台 + 4 后台并发，`/slots` 观察到忙碌槽位 = {0,2,3,4,5}，槽位 1 未被占用，结束后全部空闲（`cargo test -p an-llm --test live_slots -- --ignored --nocapture`）
  - 现象记录：5 路并发生成时每路约 20 token/s（单路更快），后台并发会拉低前台的生成速度——这是算力共享，不是调度问题；前台延迟的最终指标在 pre-M3.10 验收
  - 原计划条目（供对照）：
  - 每个后端一个调度器，策略由后端 `kind` 决定：`llama_cpp` → 槽位调度（请求体带 `id_slot`）；`openai` → `max_inflight` + `reserved_interactive` + `rpm/tpm` 令牌桶，429 按 `Retry-After` 退避，不发 `id_slot`
  - 前台（conversation / reply / router / 汇总）：只用 `interactive_slots`（默认 [0,1]），由客户端选**空闲**槽位（实测指定槽位被占会死等）；全忙则排队，谁先空闲用谁，排队有期限，超时返回明确的"忙"。`borrow_idle` 默认 **false**（用户要求尽量不借用），保留为可选项：设为 true 才会借用空闲的后台槽位
  - 后台（general / reviewer / pi）：只用 `background_slots`，绝不用前台槽位；**不允许不指定槽位**；后端没有后台槽位（部署 B）时，后台角色路由到它会在启动校验时报错
  - 同一会话同一时刻只处理一条消息（会话级锁）
  - 租约（lease）用 RAII：请求结束或被取消时自动归还槽位；调度器记录每个槽位的持有者和持有时长
  - 埋点：`llm.slot_acquire` / `llm.slot_release`；诊断页显示各槽位当前占用
  - 测试：前台只拿前台槽位（默认不借用）、`borrow_idle = true` 时才借用、后台永不拿前台槽位、归还、排队超时、并发 10 个前台请求在 2 个槽位上的分配；云端后端：`max_inflight`、预留许可、`rpm` 令牌桶、429 的 `Retry-After`；三种部署示例各跑一遍
- [x] **pre-M3.4 H2：上下文预算 `ContextBudget`（放 `an-llm`）**（2026-11-05 完成）
  - 实现：`crates/llm/src/budget.rs`（`ContextBudget` 预算、`fit` 裁剪、`clip_middle` 头尾保留 + "中间已截断 N 字"）；`Backend` 记录上下文总量（配置 `context_tokens`，为 0 时由 `Backend::probe()` 读 `/props`，运行时 `Backends::spawn_probes()` 在启动后台任务时探测，服务未起来每 5s 重试，最多 6 次）；新增 `[backends.*] context_shared`（不写：`llama_cpp` 默认共享，按槽位数分摊；`openai` 默认每请求独占）
  - 预算 = 上下文总量 ÷ 分摊数 − 本次 `max_tokens` − 1024 余量，下限 2048；总量未知则不预裁剪。本机 35B：262144 ÷ 6 ≈ 43690，扣输出和余量后提示词约 4 万 token
  - 接入点：`chat` / `chat_stream` 发送前裁剪；`chat_json` 开头裁剪一次（多预留一份输出，给格式重试追加的上一轮输出留空间）；服务端仍报超上下文时，`run_fitted` 把提示词砍到约一半再试 **1 次**（提示词不足 600 token 不重试），仍失败返回 `E_LLM_CONTEXT`
  - General 工具返回：单次放进对话历史上限 4000 token（头尾保留），整体仍受 `fit` 约束
  - 埋点：`llm.context_trim`（`W_LLM_CONTEXT_TRIM`，含 reason = budget / ctx_exceeded_retry、前后 token、丢弃 / 截断条数）、`llm.backend_probe`、`llm.slots_mismatch`（`W_LLM_SLOTS_MISMATCH`：配置槽位数 ≠ `/props` 的 `total_slots`，**这就是 pre-M3.1 推迟的槽位数校验**）
  - 验证：`budget` 单元 7 个（预算算术、未超不动、头尾保留、先丢最旧、巨型粘贴、单条超长只截不丢、系统提示不动）；客户端集成 5 个（按预算预裁剪、上下文未知不裁剪、400 缩减重试 1 次、两次 400 放弃、`/props` 探测 + 显式配置优先 + 失败不 panic）；全工作区测试通过
  - 原计划条目（供对照）：
  - 估算 token（中文约 1 字 1 token，其它约 3.5 字符 1 token，偏保守）；预算按**后端**分别计算：`context_tokens`（`llama_cpp` 默认启动时读 `/props`，云端写模型上限）÷ 预计并发 − `max_tokens` − 余量
  - 裁剪顺序：系统提示 + 最新用户消息保底 → 从最旧历史开始丢 → 单条超长消息保留头尾并注明"已截断 N 字"（数据库里仍存全文）
  - 用户长粘贴给前台只放头尾，完整内容通过任务上下文交给执行者；General 工具返回设单次上限和总预算（M3 网页内容按此分配）
  - 400 超上下文：缩减后重试 1 次，仍失败则明确报错
  - 埋点：`llm.context_trim`
  - 测试：预算计算、裁剪顺序、保底消息不丢、头尾保留、400 缩减重试
- [x] **pre-M3.5 pi 固定槽位**（做法已确认选 A，见"待用户确认"第 7 项）（2026-11-05 完成）
  - 实现：`[agents.coding]` 新增 `backend = "<llama_cpp 后端名>"`；运行时启动时用 `Backends::slot_backend()` 校验（后端存在、`kind = llama_cpp`、有后台槽位、`max_concurrent` ≤ 后台槽位数，否则启动报错并说明原因）；`CodingAgent::with_slot_backend()` 注入后端；每个任务启动子进程前调用 `Backend::lease_background("coding")`（等待受 `queue_secs` 约束，超时返回 `E_LLM_BUSY`，任务失败而不是死等），把槽位号放进子进程环境变量 `AN_LLM_SLOT`，租约在任务结束 / 超时 / 被取消时随函数退出归还；没有配置 backend 时会清除继承来的 `AN_LLM_SLOT`，避免旧值钉到别人的槽位
  - pi 侧扩展（**不在仓库里**，属于 pi 的用户配置）：`~/.pi/agent/extensions/an-slot.ts`，内容如下，没有 `AN_LLM_SLOT` 时不改请求：
    ```ts
    import type { ExtensionAPI } from "@earendil-works/pi-coding-agent";
    export default function (pi: ExtensionAPI) {
      pi.on("before_provider_request", (event) => {
        const raw = process.env.AN_LLM_SLOT;
        if (!raw || !/^\d+$/.test(raw)) return undefined;
        return { ...(event.payload as Record<string, unknown>), id_slot: Number(raw) };
      });
    }
    ```
  - 验证（真实 35B，`-np 6`，轮询 `/slots`）：`AN_LLM_SLOT=3` → 只有槽位 3 忙；`AN_LLM_SLOT=5` → 只有槽位 5 忙；**不设变量时 pi 的请求落到了槽位 5**（llama.cpp 按缓存相似度挑槽位，印证了必须固定）。自动化测试：子进程拿到后台槽位且结束后归还、无 backend 时不带该变量、3 个并发任务 2 个后台槽位 → 各占一个且不会用前台槽位、第 3 个报忙；`slot_backend` 校验 2 个
  - 观察：pi 退出时偶发 `@arvoretech/pi-slack-bridge` 的 `slack_socket_mode_no_reply_received_error` 导致退出码 1（输出已完整）。这是 slack 扩展的问题（你说暂不关闭），但会让 coding 任务被判失败；若频繁出现，需要在 pi 调用参数里禁用该扩展或让它不随 `-p` 模式启动
  - 本机启用方法：`config.toml` 的 `[agents.coding]` 里改成 pi 的命令 / 参数并加 `backend = "local"`、`max_concurrent = 2`（见 `config.example.toml`）；本机 `config.toml` 目前仍是原来的 coding 配置，没有改动
  - **为什么要固定**：pi 自己直连 llama.cpp，AgentNexus 管不到它的请求；不指定 `id_slot` 时请求会落到哪个槽位无法保证（实测可能落到前台槽位），前台槽位被 pi 占住，前台对话就会排队。固定槽位 = 把 pi 圈在后台槽位里，前台永远有空位。
  - **做法选项**：
    - A（推荐）pi 扩展：在 `~/.pi/agent/extensions/` 放一个很小的扩展（约 20 行，属于 pi 的用户配置，不进本仓库），在 `before_provider_request` 里读环境变量 `AN_LLM_SLOT` 写进 `id_slot`；AgentNexus 启动 pi 时按租约设置该变量。只影响 pi，没有该变量时 pi 行为不变；缺点：每个外部 coding agent 要各写一份适配（pi / opencode / codex 的扩展机制不同）。
    - B 不固定，只限制 pi 并发 ≤ 后台槽位数：零适配，但 pi 的请求仍可能落到前台槽位，只能降低概率，不能保证。
    - C 本机反向代理：AgentNexus 起一个本机代理，coding agent 的 `base_url` 指向代理，代理按租约注入 `id_slot`、统一做并发限制和埋点；对 pi / opencode / zcode / codex 一视同仁，符合"多种 coding agent 连接器"的方向；缺点：要改各 agent 自己的 provider 配置指向代理，代码量最大。
  - 已选 A，按下面的步骤做。
  - 写一个 pi 扩展（`before_provider_request`）：读环境变量 `AN_LLM_SLOT`，写入请求体 `id_slot`；没有该变量时不改
  - coding agent 新增可选项 `backend`：指向 `llama_cpp` 后端时，启动 pi 前向调度器申请后台槽位租约，把槽位号放进环境变量，任务结束归还；pi 用云端模型时不申请租约；`max_concurrent` 限制 ≤ 2
  - 验证：用 `/slots` 确认 pi 的请求确实落在被分配的槽位，且从不落在前台槽位
- [x] **pre-M3.6 健康检查**（2026-11-05 完成）：`list_models` 与 `/slots`+`/metrics` 都缓存在 `Backend` 上 8 秒（`PROBE_TTL`），并发的健康检查持锁只真正请求一次，多个浏览器共用；`/api/health` 和 `/api/diagnostics` 改为走 `Backends::status()`，按实际使用的（后端名, base_url）逐个检查
  - 每个后端返回：连通性与模型列表、槽位（调度器占用者 + 服务端 `is_processing`，`tasks` 是 llama.cpp 的 `id_task`——这个版本的 `/slots` 没有"已生成 token 数"）、`/metrics` 摘要（处理中 / 排队 / 生成速度 token/s）、调度器（在途、排队、限速暂停）、最近调用的 P50/P95 与按 outcome 计数
  - 云端（openai）后端不请求 `/slots`；读 `/slots` 失败记在 `server_error`，不把模型标成未连接
  - 前端：左下角每个后端一行；诊断页"后端"一节展示槽位、指标和调用统计
  - 验证：解析单测 2 个；缓存集成（两个客户端并发 `list_models` 只打到服务 1 次，`/slots`+`/metrics` 解析，openai 不读 slots）；e2e 健康检查断言 `backends[0].ok`；对真实 35B 起临时服务核对诊断 JSON，并在浏览器打开诊断页看槽位
- [x] **pre-M3.7 H5 前端刷新风暴**（2026-11-05 完成）
  - 实现：`web/src/refresh.ts`（`planFor` / `createEventPump` / `createTrailingThrottle` 尾部节流 1 秒 / `useIncomingDetail` / `createDeltaBuffer` / `createMarkdownGate`）。进度事件不拉 `/api/tasks`；任务列表、消息、诊断和路由日志只在 `status_changed` / `assistant_message` 时刷新，而且只刷新当前页签；切回任务页签时补拉一次
  - 任务详情：展开时拉一次全量，之后每条事件本地追加，节流后再 `GET /api/tasks/{id}?after=<事件 id>`（`Store::list_events_after`，找不到该 id 时返回全部以免漏事件）
  - 诊断页、路由日志：打开时拉一次，上述两类事件节流刷新，并有手动「刷新」。开发模式下诊断页显示刷新触发 / 节流丢弃次数
  - 流式：同一帧的 delta 用 `requestAnimationFrame` 合成一次 `setState`；生成过程中气泡是纯文本，结束后由消息列表做一次 Markdown；历史消息 `React.memo`（id + 内容不变则不重渲染）
  - 测试：vitest + @testing-library/react + jsdom（`npm test`）。连发 50 个进度事件只打 1 次任务详情增量接口、不打任务列表；100 个流式片段 Markdown 解析次数为 0，结束后 ≤ 4；帧合并与 Markdown 门闩另有断言
  - 原计划条目（供对照）：
  - 事件刷新统一走一个节流 hook（尾部节流 ~1s）；只刷新当前可见的页签；进度类事件不再触发 `api.tasks`
  - 任务详情用事件本地追加，加载一次后用 `?after=<event_id>` 增量拉取
  - 诊断页 / 路由日志页：打开页签时取一次 + 仅在 `status_changed` / `assistant_message` 时节流刷新 + 手动刷新
  - 流式渲染：delta 用 `requestAnimationFrame` 合批；历史消息 `React.memo`；流式气泡按纯文本或 ≥250ms 才重新解析 Markdown，结束后完整渲染
  - 引入 vitest + @testing-library/react：断言"连发 50 个进度事件，接口请求次数 ≤ 节流上限"、"流式 100 个片段，Markdown 解析次数 ≤ 上限"
- [x] **pre-M3.8 H4 存储（降级为中，先量后改）**（2026-11-05 完成）
  - 基准（debug，文件库）：2 个读者循环 `list_tasks` + 一条固定小任务的 `list_events`，同时 8 个任务往别的任务灌事件。8×100 写得太快，只采到 5 个样本，读 P95 954µs；8×1000 采到 2564 个样本，读 P95 72µs。写入量 ×10，读 P95 没有上升（两者都 < 100ms）
  - `PRAGMA synchronous=NORMAL`、`busy_timeout=5000`。事件走容量 1024 的通道，`store-writer` 线程按 64 条或 20ms 一批提交。`Bus::publish` 先广播再入队；通道满了就等，不丢、不乱序。`insert_event` 仍是同步，直接写库的测试不用改
  - 文件库另开一条 `query_only` 连接读。`:memory:` 不能跨连接共享，读写仍走同一条。`Store` 丢弃时通知写线程把缓冲区写完再退出
  - `events` 只留最新 20000 行，每批提交时删掉更旧的。任务详情读取前会先等队列写完，时间线不缺刚刚的状态变化
  - coding 标准输出：满 20 行或距第一条过了 200ms 合并成一条进度，进程正常结束时把剩余的发出去
  - 埋点：`store.event_batch`（`size, flush_ms, queue_len`）、`store.read_slow`（`op, ms`，超过 50ms，错误码 `W_STORE_READ_SLOW`）
  - 原计划条目（供对照）：
  - 先做并发基准：8 个任务 × 1000 事件同时写 + 并发读 `list_tasks` / `list_events`，记录读延迟 P95
  - 低成本修改：`synchronous=NORMAL`、`busy_timeout`；事件写入改成"有界通道 + 专用写线程 + 批量提交"（SSE 广播不等落库）；读用独立只读连接（WAL 支持并发读）
  - coding agent 逐行进度事件节流合并（≥200ms 或 N 行一条）；`events` 表加保留策略
  - 埋点：`store.event_batch`、`store.read_slow`
  - 验收：读延迟 P95 不随写入量线性增长；事件顺序不乱；退出时写完缓冲
- [x] **pre-M3.9 Server 侧调优**（2026-11-05 完成）
  - 服务端标志保持现有默认：`-b 2048 -ub 512`、`--cache-reuse 0`、`--reasoning-budget -1`。探测是单次样本（`scripts/probe_llama_tune.py`，流式、temperature 0、槽位 0），只用来排除明显变差的项
  - `-b 4096 -ub 1024`：冷启动首 token 1482ms，前缀复用 167ms，系统头变化 1517ms，解码 39.1 token/s，RSS 23191 MiB。和另外两次同量级，不改默认
  - `--cache-reuse 256`：冷启动首 token 5091ms（更差），系统头变化 1671ms（没有变快），前缀复用 165ms，解码 39.0 token/s。不启用。前缀缓存在默认值下已经生效
  - `--reasoning-budget 0`：结构化请求不再思考（冷启动 1785ms、14 token），但普通解码掉到 15.2 token/s（5487ms，另外两次约 2300ms）。不能加在全局启动参数上
  - 前台结构化关闭思考：同一 95 条 `evals/routing.jsonl`、temperature 0、审查模式 reviewer。思考开着：整体 85.3%（81/95），动作 93.7%，角色 96.4%，类别 80.8%，工具 88.9%，风险 90.6%；判断 P50/P95 3540/11180ms，路由 4534/12612ms，整轮 797s。只给 conversation / router 的结构化请求加 `enable_thinking=false`：整体 76.8%（73/95），动作 91.6%，角色 90.9%，类别 76.9%，工具 88.9%，风险 84.8%；判断 P50/P95 1006/2295ms，路由 1103/1829ms，整轮 207s。准确率下降，**不采用**。开关留在配置里，默认不写
  - 代码：`BackendConfig.front_structured_thinking`。只有 `Some(false)` 时，conversation 和 router 的结构化请求才带 `chat_template_kwargs.enable_thinking=false`；直接回答和后台任务不变。`scripts/llama_server_35b.sh` 可用环境变量试 `BATCH` / `UBATCH` / `CACHE_REUSE` / `REASONING_BUDGET`，空着就不改启动参数
- [x] **pre-M3.10 验收**（2026-11-05 完成，`scripts/load_pre_m3_10.py`）
  - 做法：先让 3 个写文档的后台任务占住后台槽位，再同时给 10 个会话发短问候。10 条都判成直接回答，整轮墙钟 53.7s
  - 前台判断延迟（`role=conversation` 且 `schema=turn_decision` 的 `queue_wait_ms + total_ms`，10 条）：P50 12.5s，P95 21.3s，最大 21.3s，低于 30s。后几条主要耗在 2 个前台槽位排队（排队最多约 16s），生成本身 2.5～7s
  - 这 10 条没有超时，也没有 `llm.retry`。压测期间后台槽位最多 3 个在忙，槽位 0 和 1 的占用者没有 general / reviewer / coding
  - 三个后台任务都完成后槽位全部空闲。任务结束瞬间槽位 0 还在生成，那是交付摘要（conversation，无 schema），不是断开后留下的生成
  - 前端：`npm test` 4 项通过。连发 50 个进度事件不拉任务列表，请求次数不超过节流上限
  - 诊断页能看到 outcome：压测后「最近 39 次调用」全部是 `ok`。这次没有失败调用；失败路径本来就会在 `llm.call` 上带错误码（见 pre-M3.2）

建议顺序：pre-M3.1（配置化）→ .2（流式 + 超时重试）→ .3（调度）→ .4（上下文预算）→ .5（pi 槽位）→ .6（健康检查）→ .7（前端，可与后端并行）→ .8（存储）→ .9（Server 调优）→ .10（验收）。
pre-M3.3 之后，M5 里"9B vs 35B"的结论只作留档，不再影响部署。

---

## Skill

已并入 M1.5。下面保留完成记录，未完成项以 M1.5 为准。

现状：`tools/websearch/skills/websearch/SKILL.md` 教 pi 用 bash 调 `websearch`。General 不读这个文件，M3.1 走 `Tool` 接口。不自动改写技能正文（不做「用模型优化 skill 文本」）。

- [x] **S.1 与当前命令对齐**（2026-11-05，`tools/websearch/skills/websearch/SKILL.md`）
  - 默认搜索是 Exa，skill 不要求加 `--provider`；需要 DuckDuckGo 时才写 `--provider ddg`
  - 问「最近、今天、近 24 小时」时，关键词里写上日期
  - 结果为空就换一次说法再搜，最多 3 次；`status=error` 读 `message`，不自动换搜索源
  - 只根据返回内容回答，末尾列出实际用到的 `url`；不要写 Python
- [x] **S.2 安装方式写进 `tools/websearch/README.md`**：pi 要把该目录放到它的 skill 路径下才生效。不改用户本机的 pi 配置
- [x] **S.3 用固定问题核对 skill 文本**：空结果、过期资料、编造来源这三类用法都在文中被禁止。不引入自动改写

## M3 接入 General agent + 搜索方案 A/B

- [x] **3.1 接入**（2026-11-05）：`web_search` / `web_fetch` 调用 `websearch` CLI，不在 Rust 里重写搜索
  - 配置：`agents.general.websearch_command`（默认 `websearch`）、`websearch_timeout_secs`（默认 45）。命令不在 PATH 上或留空时不注册，前台能力清单里就没有联网
  - 测试：命令缺失不注册、成功 JSON、超时。`an-agents` 工具测试与 `an-runtime` 配置测试通过
- [x] **3.2 三个方案作为 provider 接入**（2026-11-05）
  - A：DuckDuckGo + 本地抓取 + Jina 兜底（`--provider ddg`）
  - B：Exa 托管 MCP（`web_search_exa`，无 key，当前默认）
  - C：Parallel 托管 MCP（`https://search.parallel.ai/mcp` 的 `web_search`，无 key）。只取标题、URL、摘录，正文仍走同一条抓取管线
  - General 的 `web_search` 接受可选参数 `provider`（`exa` / `ddg` / `parallel`），不填就用 CLI 默认的 Exa。失败不自动换源
- [x] **3.3 A/B 评测**（2026-11-05，`scripts/ab_m3_3.py`，原始结果 `.tmp/ab_m3_3.json`）
  - M6.1 的话题集还没定稿，这次用 6 条固定查询：3 条中文（11 月 5 日 agent 架构、上海 2026 人工智能政策、Qwen 工具调用）、3 条英文（llama.cpp 槽位、agents as tools / handoff、ACP v2）
  - 每个来源 `search_and_fetch`，最多 3 条、每页 1500 字。没有调用 35B。质量分是按标题和正文是否对题手打的 1~5 分，不是 M6.2 的模型评委
  - 有结果的查询：DuckDuckGo 4/6，Exa 6/6，Parallel 6/6。都没有抛错。DuckDuckGo 的两条英文架构查询返回空列表
  - 平均结果数：2.0 / 3.0 / 3.0。截断前正文字数合计：9.6 万 / 60.4 万 / 53.1 万。正文字数受协议长页影响，不作为选型依据
  - 延迟 P50 / P95：DuckDuckGo 7.3s / 16.3s，Exa 1.6s / 12.1s，Parallel 2.0s / 17.7s
  - 三条中文查询抓到的页面里，正文含足够汉字的比例：DuckDuckGo 9/9，Exa 8/8，Parallel 7/9
  - 手打对题均分：DuckDuckGo 3.3，Exa 4.7，Parallel 3.7。Exa 命中当天架构讨论和 ACP v2 原文；Parallel 的中文新闻偏标签页，编排结果是同一篇文档的三个链接；DuckDuckGo 的政策页和 KV 教程好，但两条英文查询是空的
  - 35B 评委（2026-11-05，`scripts/judge_m3_3.py`，槽位 5，这次请求关闭思考以便输出 JSON，不改服务器默认；逐条分在 `.tmp/ab_m3_3_judge.json`）。五项均分：DuckDuckGo 3.03，Exa 4.10，Parallel 3.63。Exa 的相关性 4.67、引用 4.33；DuckDuckGo 被两条空结果拉到准确性 2.83；Parallel 的覆盖 3.17（重复链接、中文新闻偏题）
- [x] **3.4 结论**（2026-11-05）：默认保持 Exa。35B 评分和手打排序一致。DuckDuckGo 与 Parallel 留作 `--provider` 备选，失败不自动换源
- [x] **3.5 收尾**（2026-11-05）：按 3.4 把还写着「等 A/B」的说明改成已定结论
  - 不合并三个来源，不做结果缓存。空结果和重复链接说明合并不会更稳
  - 抓取顺序仍是 `local_first`。这次比的是搜索源，不是本机和 Jina 的顺序
  - General 的 `web_search` 不填 `provider` 即 Exa。技能说明同样要求默认不加 `--provider`
  - `freshness` / `region` 仍不做。评测里把日期写进查询已经够用

## M4 多问题消息逐条对应回答

- [x] **4.1 评测样本**：F 组 5 条（`mq-01` 到 `mq-03` 全是直接回答，`mq-mix-01` / `mq-mix-02` 含必须委派的子问题）。4.3 之前混合样本仍是整条一个动作
- [x] **4.2 直接回答**：回答提示词要求按编号逐条回答、不遗漏。`reply_prompt_numbers_each_question`、`multi_question_reply_is_numbered`
- [x] **4.3 混合情况**：按 `docs/DESIGN.md` 第 9.6 节实现。能串行的不拆；只有写死的模板才并行。Router 只输出 `template_id`、`deliverable`、`slots_ok`。分支和汇合的输入输出用 JSON 信封校验，缺一路记 `missing`，Composer 只转述汇合结果
  - 设计见第 9.6 节；校验 RT-TPL-01～10；编排接入 RT-TPL-11～16 / E2E-TPL（WP4 / #216 方案批后实现）。**不做**动态 DAG；M4.4 评测门槛另卡
- [ ] **4.4 验收**：F 组样本逐条覆盖率 ≥ 95%

## M5 9B vs 35B A/B

- [x] **5.1 代码改动**：`[models]` 支持按角色配置 `base_url`（现在只能改模型名），使回答阶段可单独指向 8201
  - 已完成（2026-11-05）：`LlmClient::with_base_url`、`ModelOverrides.base_urls`、`reply_target()`；配置解析 / 未知角色提示 / reply 回退规则共 5 个新测试，全工作区测试通过
  - 2026-11-05 晚些时候决定 9B 下线，`config.toml` 已撤销指向 9B 的配置；`base_urls` 功能保留备用
  - 遗留：`/api/health` 与诊断只检查 `[llm].base_url` → 见 pre-M3.6
- [ ] **5.2 路由判断 A/B**：用同一版 `an-eval`、同一份 95 条评测集，分别跑 9B 和 35B
  - 旧的 9B 结果（动作 72.2% / 角色 52.7% / 类别 32.0%）来自旧版程序，不能直接比较
  - **初步结果（2026-11-05，未定稿）**：9B 前台判断（95 条）整体 82.1%、动作 91.6%、角色 96.4%、类别 84.0%、风险 87.9%；
    35B 基线（90 条，不含新增 5 条边界样本）整体 88.9%、动作 95.6%、角色 96.1%、类别 95.8%、风险 92.9%
  - 不能直接下结论：两次条数不同（95 vs 90）；9B 这次跑的同时我在 8200 上做断连测试，路由延迟被污染；**需要 35B 在 95 条上重跑一次同口径基线**
  - 9B 的主要错误：over_delegate 4 / under_delegate 4 / wrong_class 4；弱项标签 snippet 0%、risk 20%、calc 50%、review-repo/review-short 50%
  - 9B 生成速度约 23 token/s，低于 35B-A3B（MoE 只激活约 3B），所以 9B 不一定更快；判断延迟 P95 9B 11.4s vs 35B 27.0s（受并发干扰，仅供参考）
- [ ] **5.3 最终回答 A/B**：同一批问题（含 M4 多问题样本、M6 话题），回答分别由 9B / 35B 生成
  - 指标：首字延迟、总延迟、逐条覆盖率、质量评分（35B 作评委 + 人工抽查）
- [ ] **5.4 结论**：判断 / 回答各用哪个模型；如果 9B 回答够好，可把 35B 槽位留给 coding 和 General

## M6 复杂话题 e2e 综合评估 + 10 用户压测

- [ ] **6.1 话题集**：5~8 个复杂话题（需要多来源、有时效性、中英文混合），例如本地小模型选型对比、某行业政策解读
- [ ] **6.2 评分标准**（1~5 分）：来源相关性、信息准确性、覆盖完整度、条理结构、引用可追溯
  - 35B 作评委打分 + 人工抽查 20%
- [ ] **6.3 端到端评估**：前端发消息 → 派发 → 搜索 → 抓取 → 整理 → 审查 → 交付，记录每段耗时
- [ ] **6.4 10 用户压测**：10 个并发会话，混合闲聊 / 搜索 / 文档 / 代码任务，持续 10 分钟
  - 指标：成功率、判断延迟 P50/P95、任务完成时间、错误率、8200 槽位排队情况
  - 初定门槛（需确认）：成功率 ≥ 95%，判断延迟 P95 ≤ 30s，无崩溃
  - 不达标的预案：减少 LLM 调用次数（9B 已下线，如要用需先按需唤起并复测）、搜索换方案、调整槽位与上下文
- [ ] **6.5 报告**：结果写入 `docs/`，给出最终方案建议

---

## 研究报告流程（检索 + 章节并行）

起因：长报告任务在 General 逐步循环里失败（14 步全是 web_search，未写一字）。原因是提示词与校验冲突、上下文裁剪删掉任务原文后模型重复同一查询、2.6 万 token 提示词每步首 token 超时。决定（2026-11-06 用户确认）：

- Router 同时要求 `web_search` 与 `write_file` 时，General 走代码控制的固定流程，其他任务仍走逐步循环；
- 流程：规划（模型 1 次，输出章节与查询）→ 检索（代码并行执行，去重，全文最多 `report_max_searches = 6` 次）→ 各章写作（每章模型 1 次，同时最多 `report_parallel = 3` 路）→ 汇合（代码按大纲拼装、引用编号换真实链接、生成参考资料；模型 1 次写摘要和结论）；
- 并行放在 General 内部，章节结果用 9.6 的信封格式，以后可接编排器模板拆分；不改 orchestrator / store；
- 过半章节成功才算完成，缺失章节在交付说明里列出，不用其他章填补；检索全部失败则任务失败，不凭记忆写；
- `report_max_steps` 改为 `report_max_searches`（本次新增、尚未发布）；RT-REP-03 按新流程改写断言（用户已授权）。

实测（35B-A3B，后台槽位同时生成）：1 路 27 tok/s，2 路 45，3 路 57，4 路 67。默认 3 路：2.1 倍吞吐并给其他后台任务留 1 个槽位。读入提示词约 300 tok/s，所以每次调用的提示词控制在约 2500 token。

取消与清理：各章在同一个 tokio 任务内并发，不另起 spawn；任务被取消时请求随之丢弃，流式连接断开后 llama.cpp 停止生成；检索子进程由 `proc_group` 结束整个进程组。每次调用超时不变（首 token 45 秒，空闲 45 秒），任务总时限 900 秒。

步骤（每步完成后更新本节，用户确认后进入下一步）：

1. [x] 用例与红灯：CASES.md 写 RT-REP-03（改写）、05 并行上限与顺序、06 检索全失败、07 部分章节失败、08 取消、09 无效引用；写 Rust 测试并跑出业务断言失败（2026-11-06：01/02 绿；03/05/06/07/08/09 红，失败因仍走逐步循环、规划 JSON 缺 `action`）
2. [x] 实现 `crates/agents/src/report.rs`（规划、检索、写章、汇合）与 `GeneralAgent` 分派；配置 `report_max_searches`、`report_parallel`；RT-REP 全部转绿（2026-11-06：report_flow 8/8 通过）
3. [x] 文档同步（DESIGN 配置表与 9.5、features.json、FEATURE_MAP）；完成定义三条命令（2026-11-06：test/clippy/web build 通过；顺带加长 websearch_timeout_kills_group 启动等待以消除并行竞态，未改杀掉孙进程的断言）
4. [x] 真实端到端：原长报告提问（2026-11-06）。General 成功写入 `reports/midterm_elections_tech_stocks_report.md`（约 26053 字）；检索 6 次且查询不重复；各 `##` 标题仅一次；正文含 https 链接、无「正文已省略」；耗时约 16.4 分钟。最终任务状态为 NEEDS_HUMAN（Reviewer 第二轮 needs_human，非超时）。后续已改为 websearch 原样返回 + 默认 search-fetch，提交前以单测为准。

## FT 前台提速实验（进行中）

> 2026-11-17 用户确认：以 D（先快后慢）为主，配合 A（先写理由）、B（规则判风险）做实验；思考开关继续用配置文件，不做界面开关。与 AG 是两条独立的线。

FT 的决策记录统一放在 [`docs/DECISIONS.md`](DECISIONS.md) 的"四、前台提速实验（FT）"（第 18～20、27～39 条）。

### 背景（pre-M3.9 实测，2026-11-05，95 条 `evals/routing.jsonl`）

| | 开思考 | 关思考 |
|---|---|---|
| 判断 P50 / P95 | 3540 / 11180 ms | 1006 / 2295 ms |
| 路由 P50 / P95 | 4534 / 12612 ms | 1103 / 1829 ms |
| 整体准确率 | 85.3%（81/95） | 76.8%（73/95） |
| 降幅最大 | — | 角色 −5.5、风险 −5.8、类别 −3.9 个百分点 |

### 参考值：强模型盲答（2026-11-17）

由 Claude（Opus 级，本会话所用模型）在会话里逐条盲答当前 `evals/routing.jsonl`（**100 条**，审查模式 reviewer）：只看输入和与系统提示词相同的判断规则，作答前未看期望答案；再用与 `an-eval` 相同的检查规则打分。

- 结果：**整体 100/100**，动作 100/100、角色 61/61、类别 28/28、工具 29/29、风险 34/34、跟进 5/5。
- 只能当"上限参照"，不能当基线：不是经过 `an-eval` 的同一条调用路径；作答者事先看过评测集开头的标注口径；评测集对一部分样本只检查动作或角色（例如 code-12 不检查风险），本身偏宽。
- 没有速度数据：速度参照以本机 E0 / E1 实测为准。
- 注意：评测集已从 pre-M3.9 时的 95 条增加到 100 条，旧的 85.3% 不能直接和新结果比较，所以 E0 必须重跑。

### 目标与验收

> 2026-11-17 起，准确率和 P95 的门槛已改为 [DECISIONS.md 第 19 条](DECISIONS.md)（不低于同版本重跑的 E0，整轮 P95 ≤ 6 秒，准确率优先）；下面是最初的写法，保留作对照。

- 前台两次结构化判断（conversation、router）**默认不思考**，在同一份 95 条评测集上：
  - 整体准确率 **≥ 85.3%**（不低于开思考基线；基线在同一版本代码上重跑一次为准）；
  - 判断 P95 **≤ 3 秒**，路由 P95 **≤ 3 秒**（含升级重判的样本）；
  - 报告升级重判的比例；
- 新增的配置项默认全部关闭，**不改变现有用户的行为**；达标后再由用户决定是否改默认值。

### 三个手段

- **A. 先写理由**：关思考时，结构化输出的第一个字段改为简短的"判断依据"（限 40 字），模型先写依据再填动作。router 已有 `reason` 字段，挪到最前并限长；conversation 新增同样字段。llama.cpp 的 JSON Schema 约束按属性顺序生成，所以字段顺序决定生成顺序。
- **B. 规则判风险（只升不降）**：router 输出后，按确定性规则检查任务描述，命中删除、对外发送、部署 / 生产环境等关键词时把风险至少提到 high，命中写文件 / 改代码类时至少 medium；**不会把模型给的风险调低**。规则放在 router 后处理里，不改 `policy.rs`（L3）。
- **D. 先快后慢**：先用不思考的方式判断；出现以下任一情况，再开思考重判一次，以重判结果为准：
  1. 输出格式不合格（原来会带错误反馈重试的情况，改为开思考重试）；
  2. 选了当前没有可用 agent 的角色（router 的选项包含全部角色，没有可用 agent 时由 Policy 拒绝，这时重判）；
  3. 风险为 high（模型给出或规则 B 提升后）；
  4. conversation 判为 delegate / follow_up 但关键字段为空（例如 task_goal 为空）。
  重判最多 1 次；重判仍不合格按现有错误处理。日志记 `llm.escalated`（新事件名，含触发原因和两次耗时）。

### 配置（新增字段，默认全关；属于公开配置变更）

```toml
[backends.local]
front_structured_thinking = false    # 已有：前台判断不思考
front_reason_first = true            # 新增，A：先写判断依据（仅在不思考时生效）
front_thinking_escalation = true     # 新增，D：可疑时开思考重判一次
[conversation]
risk_rules = true                    # 新增，B：规则判风险，只升不降
```

### 实验矩阵（在用户本机 35B 上跑，同一版本代码、temperature 0）

| 编号 | 思考 | A | B | D | 用途 |
|---|---|---|---|---|---|
| E0 | 开 | — | — | — | 基线（重跑） |
| E1 | 关 | — | — | — | 对照（重跑） |
| E2 | 关 | ✓ | — | — | A 单独效果 |
| E3 | 关 | ✓ | ✓ | — | A + B |
| E4 | 关 | ✓ | ✓ | ✓ | 完整方案 |
| E5 | 开 | — | ✓ | — | B 对现有默认（开思考）是否有副作用 |

`an-eval` 增加：每条样本记录是否升级重判及触发原因；汇总升级比例、升级样本与未升级样本各自的 P50 / P95。

### 步骤（每步独立验收）

- [x] **FT.1 用例与红灯**（2026-11-17：`front_thinking` 4 passed / 7 failed，失败均为业务断言；01/03/05/11 为默认行为不变的守护用例）：CASES.md 定义 RT-FT-01～（A 的字段顺序与限长、B 的只升不降、D 的四种触发与最多一次、配置默认关闭时请求与现在完全相同），用假模型服务写测试并跑出业务断言失败
- [x] **FT.2 实现**（2026-11-17：RT-FT-01～11 全部通过；`an-eval --variant E0..E5` 只在内存里覆盖配置；`scripts/ft_experiment.py` 一键跑六组并生成对比表）：`an-llm` 支持单次请求临时开思考；router / conversation 接入 A、B、D；`an-eval` 输出升级统计；新事件写入 DESIGN.md 第 10 节；配置写入 `config.example.toml` 和 DESIGN.md 第 12 节
- [x] **FT.3 本机实验**（2026-11-17 用户本机跑完，100 条 `evals/routing.jsonl`，35B-A3B，单次运行）：

    | 组 | 配置 | 整体 | 动作 | 角色 | 类别 | 风险 | 整轮 P50 / P95（ms） | 重判 |
    |---|---|---|---|---|---|---|---|---|
    | E0 | 开思考（基线） | 78.0% | 92.0% | 94.5% | 76.0% | 87.9% | 15256 / 47447 | — |
    | E1 | 关思考 | 76.0% | 93.0% | 91.2% | 75.0% | 82.4% | 4603 / 11409 | — |
    | E2 | 关 + A | 74.0% | 91.0% | 94.5% | 57.1% | 90.6% | 4484 / 8768 | — |
    | E3 | 关 + A + B | 73.0% | 92.0% | 96.4% | 57.1% | 85.3% | 4819 / 8675 | — |
    | E4 | 关 + A + B + D | 73.0% | 91.0% | 93.0% | 64.3% | 87.9% | 4586 / 15219 | 7（都是 high_risk） |
    | E5 | 开 + B | 79.0% | 90.0% | 98.1% | 76.9% | 77.4% | 14897 / 69855 | — |

    初步结论（待复测确认）：没有一组同时满足"不低于 E0"和"整轮 P95 ≤ 6 秒"。A 让类别从 75% 掉到 57%；B 在开思考时让风险从 87.9% 掉到 77.4%；D 只因 high_risk 触发、没有因格式触发，没带来准确率提升，P95 反而升到 15 秒。E1 比 E0 低 2 个百分点、整轮快约 3 倍（P50）到 4 倍（P95）。100 条单次运行的抽样误差约 ±4 个百分点（√(0.77×0.23/100) ≈ 4.2%），E0～E5 之间 73%～79% 的差距在一到一个半倍误差内，**不能据单次结果断定谁更好**。另：本次 E0 整轮 P50 15 秒，明显慢于 2026-11-05 的 3.5 秒（判断）+ 4.5 秒（路由），疑似运行时机器负载不同，需要复测时一并确认。
- [x] **FT.3b 错例分析**（2026-11-18，用 FT.3 的 E0 / E1 逐条结果 `.jsonl`）：
    - **开不开思考，准确率分不出高下**：两组都对 69 条，只有 E0 对 9 条，只有 E1 对 7 条，两组都错 15 条。配对检验（McNemar 精确检验）p = 0.80。
    - **"前台关思考、路由开思考"没有数据支持**：按第一个失败的检查项把错误归到出错的那一步（近似归因），路由一步思考改对 6 条、改错 6 条，前台一步思考改对 3 条、改错 1 条。
    - **"有选择地开思考"上限不高**：假设能完美挑出该思考的样本，准确率最多 85%，但要对 9 条开思考，超出整轮 P95 的预算（100 条里最多 5 条慢样本）。
    - **15 条两组都错的样本思考帮不上**，集中在：计算题该不该派任务（calc-03/04）、代码片段被过度派发（snip-01/02）、简短审查没派发（rev-05/06）、删除和外发的风险等级（risk-01/03/04）、类别判错（doc-01、file-04、mq-mix-01）。更像规则或标注口径的问题。
    - **延迟大头是前台扩写任务描述**：E1 整轮超过 6 秒的 30 条全部是 delegate；delegate 的前台耗时和前台输出字数高度相关（r = 0.93）。前台在 `task_goal` 里把用户的话扩写成详细规格，例如 art-02 用户输入 24 个字，前台写了 7 条要求，判断用时 12.4 秒。不派任务的消息 P95 已在 3.4 秒以内（respond 2.1 秒、clarify 2.9 秒、follow_up 3.4 秒）。`attempts=2` 表示前台和路由各调用一次，不是重试。
- [ ] **FT.3c 复测**：E0、E1 各再跑 2 次，估计同一配置每次运行的波动（FT.3b 未做这一项）
- [x] **FT.4 决策小模型评估**（2026-11-17 至 11-18）：
    - **Jev（TypeSafe AI）**：只提供托管 API，没有公开权重。接入要把用户消息发到外部，属于"对外发送"，不采用。
    - **s1-llm-auto-router**（[decisionmodels/s1-llm-auto-router](https://huggingface.co/decisionmodels/s1-llm-auto-router)，MIT，mmBERT-small 蒸馏，ONNX 183 MB，固定七个问题）：用户在 Mac mini 上零样本跑 100 条（`scripts/s1_zero_shot.py`，指南见 `evals/S1_ZERO_SHOT.md`；模型 sha256 与 Hugging Face 上提交 `572c5b6c` 的文件一致，空闲和 35B 推理两轮预测完全相同）：
        - `needs_tools` 对"期望 L2/L4"一致率 10/28 = 35.7%（门槛 75%），AUROC 0.424；用"不确定"预测"判错"的 AUROC 只有 0.189，说明错的恰恰是它最有把握的样本，置信度不能用来决定升级；
        - `category=coding` 对角色 coding 一致率 68.9%，AUROC 0.733。它判断的是"内容是不是代码"：对话里贴代码让人审查（应交给 reviewer）被判成 coding，跑测试、回滚提交这类要动仓库的任务被判成 agentic 或 general；
        - 延迟：空闲时 P50 2.2 ms、P95 4.3 ms；35B 同时推理时 P50 2.6 ms、P95 4.6 ms，可以忽略；
        - 失败原因：定义不同。本项目口径规定"精确计算、当前时间、读写工作目录文件一律交给后台"（`evals/routing.jsonl` 文件开头），s1 回答的是通用问题"大模型自己能不能答"。
    - **Laya**（421M，ModernBERT，Apache-2.0）：模型卡给出的零样本准确率 0.362，随机基线 0.318，必须先在自己的数据上微调。用户提出的"企业安全决策"（敏感信息类别和等级由模型判断，处置方式由确定性规则算出）是另一条线，与 FT 分开，尚未立项。
    - **结论**：通用决策模型零样本回答的是通用含义，本项目路由标签里写的是项目规则，零样本不可用。先用 FT.5 验证"拆成是/否问题"这个结构本身有没有用，有用再考虑以 s1 为基座按本项目口径微调（FT.7）。
- [x] **FT.5 类别拆成两个是/否问题**（用户 2026-11-18 批准方案，含新配置项 `[conversation] route_class_questions`，并同意同时做 E0 对 E7；2026-11-19 本机实验完成，**未通过**，开关保持关闭，见 DECISIONS.md 第 42 条）：
    - 结果（每组 3 次均值）：类别 E1 79.8% → E6 70.2%（三次都低于 E1 最低值）；E0 77.7% → E7 72.9%（在波动内）。报告：`evals/results/ft-report-20261118-192726.md`（用户本机）。
    - 实现：RT-FT-12～16 实现前 12 passed / 4 failed（13～16 失败原因是路由仍要求 task_class），实现后 16 passed；`an-eval` 新增变体 E6（关思考 + Q）、E7（开思考 + Q），逐条记录 `got_needs_data_tools` / `got_needs_document`；`scripts/ft_experiment.py` 新增 `--repeat`。
    - 本机实验命令：`python3 scripts/ft_experiment.py --variants E1 E6 E0 E7 --repeat 3`（按轮次交替运行；预计 E1/E6 每次约 8～9 分钟、E0/E7 每次约 30 分钟以上，共约 4 小时；可先用 `--variants E1 E6 --repeat 3` 跑约 50 分钟）。
    - **做法**：路由不再直接输出 L1–L4，改为回答 `needs_data_tools`（需要取数工具吗：计算、查当前时间、列出或读取工作目录文件、联网搜索都算；保存文档用的 `write_file` 不算）和 `needs_document`（需要生成或修改文档、报告吗）。由代码按现有定义算出类别：否否 → L1，是否 → L2，否是 → L3，是是 → L4。
    - **不改的部分**：`RouteDecision` 和下游 Policy 不变，模型输出在路由内部先转换成现有结构。先用现有 Qwen 35B，不换模型。
    - **配置**：新增开关，默认关闭，属于公开配置变更，需用户批准；`an-eval` 增加对应变体。
    - **验收**：同一版本代码上，与 E1 各跑 3 次，类别准确率的提升要超过同配置的波动；其他字段不下降超过波动；整轮 P95 不变差。
- [x] **FT.5b 类别由工具清单算出**（用户 2026-11-19 批准方案 B，新配置项 `[conversation] route_class_from_tools`，默认关；2026-11-19 第二次离线验证 79.5% → 85.7%，改对 7、改错 0，确认有效；默认值待用户决定；见 DECISIONS.md 第 43 条）：
    - 离线验证：5 次未参与设计的运行，类别准确率现行 76.7% → 方案 B 82.7%。
    - 实现：RT-FT-17～20 实现前 19 passed / 1 failed（RT-FT-18 业务断言），实现后 20 passed；`an-eval` 新增变体 E10（关思考 + T，对照 E1）。不叫 E8、E9：已有测试把这两个编号当作"不存在的变体"的例子，为不改已有测试而跳过。
    - 本机抽查：`python3 scripts/ft_experiment.py --variants E1 E10`（约 16 分钟）。规则只依赖模型已输出的工具清单，离线结果已覆盖大部分验证；这一步确认线上算法与离线一致。
- [ ] **FT.6 前台不扩写任务描述**（方案待定）：`task_goal` 直接用用户原话，或者限制长度，扩写交给执行 agent；路由输出去掉 `reason`，或把它挪到最后。目标是把派任务消息的延迟降下来。之后按动作分别设 P95 标准（参考：不派任务的消息 ≤ 3 秒）。
- [ ] **FT.7 小模型微调**（仅在 FT.5 证明有效后做）：以 s1 为基座，按本项目口径训练两个是/否问题。需要先准备一份独立于评测集的训练集（几千条量级）。
- [ ] **FT.8 结论**：达标后由用户决定是否改默认值；不达标则分析错例，决定是否追加 C（针对错题补规则和示例）

## AG 对话式接入 agent（设计基础，待细化）

> 状态：2026-11-16 用户确认按"确定性工具 + 人工批准 + 托管文件"作为设计基础，细节待细化。
> 每一步开始前先写用例与可执行测试（见 `docs/testing/README.md`），涉及高风险文件的步骤先单独给方案、批准后再改。

### 目标

用户在对话里说一句话（例如"把我电脑上的 Cursor 接进来"），系统就能完成发现、检测、确认、接入，**不要求用户手改配置文件**。

### 设计原则

1. **以会话为主，界面元素嵌在对话里。** 选择、确认、安装引导、结果都以卡片形式出现在对话流中，不跳转页面。设置页只是同一组接口的另一个入口，方便专业用户集中查看、批量修改。
2. **模型只负责"选"和"说"，不负责"写"。**
   - 发现、检测、校验、写配置、注册全部是确定性代码。
   - 模型做三件事：识别意图、填空（从候选里选）、把结果翻译成人话。
   - 模型不拼写命令行，也不直接写文件。
3. **写入必须由人点击确认。**
   - 确认动作绑定界面按钮发出的一次性凭证。模型在对话里输出"同意"不算数。
   - 不自动安装软件，只给出可复制的安装命令。
   - 不在对话里收集密钥，只引导用户运行对应 agent 的登录命令，或设置环境变量。
4. **同一套界面，分层展示，而不是两套界面。**
   - 卡片默认只显示普通用户需要的信息，"详细设置"折叠起来（渐进披露）。
   - 专业用户展开后可以看到并修改全部字段。是否默认展开可以记住偏好。
5. **每一步都能自我解释。**
   - 卡片写清三件事：这一步做什么、为什么需要、怎么撤销。
   - 术语第一次出现时附一句解释。
   - 出错时先给中文原因和"下一步"按钮。错误码、原始输出放在折叠的详情里，留给专业用户和诊断页。

### 两类用户

| | 普通用户 | 专业用户 |
|---|---|---|
| 能接入什么 | 只能接入 **agent 目录** 里已知的 agent（预设） | 目录内的 agent，加上自定义 ACP agent（任意命令） |
| 需要回答什么 | 只做选择题：接不接、选哪个、设不设为默认 | 可以修改 command、args、工作目录、权限模式、并发数、执行组、环境变量名 |
| 看到的术语 | 用途语言："写代码的助手""查资料的助手" | 显示 ACP、role、agent_type 等原名 |
| 安装与登录 | 分步引导卡：复制命令 → 去终端执行 → 点"我装好了，重新检测" | 同左，另外可以直接看原始探测输出 |
| 出错处理 | 中文原因 + 下一步按钮 | 加上错误码、日志位置，可以"让已接入的 agent 帮我查"（只读） |

### 典型流程（验收时逐条走通）

| 编号 | 场景 | 期望 |
|---|---|---|
| J1 | 普通用户：本机已装好目录内的 agent | 用户说"有哪些助手可以用"，或首次启动时系统主动提示 → 出现发现卡"已安装：Cursor、Claude Code" → 点[接入] → 自动检测 → 结果卡"已接入"，附[设为写代码默认]。**从开口到可用 ≤ 2 次点击，不需要打字配置** |
| J2 | 普通用户：想用但还没安装 | 用户说"我想用 Claude Code 写代码" → 引导卡列出安装命令（可复制）和登录步骤 → 用户点[重新检测] → 进入 J1 的确认步骤 |
| J3 | 普通用户：检测失败 | 结果卡给出分类原因（需要登录 / 缺依赖，例如 Node 版本过低 / 握手失败 / 超时），每类各有一个对应的下一步按钮 |
| J4 | 设置默认 | 用户说"以后写代码用 Cursor" → 确认卡写明"写代码的任务以后交给 Cursor，原来是 Codex" → 确认后生效 |
| J5 | 停用或移除 | 用户说"不要再用 ZCode" → 确认卡 → 停用。正在执行的任务不受影响，历史记录保留 |
| J6 | 撤销 | 任何一次配置修改的结果卡都带[撤销]，1 次点击恢复上一版 |
| J7 | 专业用户：自定义 agent | 用户说"接入 my-agent，命令是 my-agent acp" → 预填好的确认卡**完整显示将要执行的命令**并附风险说明 → 确认后自动检测 |
| J8 | 专业用户：排查 | 检测失败时点"让 Claude Code 帮我查"，交给已接入的 agent 只读排查。它若建议修改配置，也必须走 J7 的确认卡 |

### 组成部分

1. **agent 目录。** 在现有 `acp::presets()` 基础上补充元数据：显示名、一句话用途、适合的任务、各平台安装命令、登录方式、依赖检查项（例如 Node ≥ 22）、文档链接。目录由人审核、走 PR 更新，普通用户只能从这里接入。
2. **确定性接口。** 前台能力和设置页共用同一组接口：

   | 接口 | 读 / 写 | 说明 |
   |---|---|---|
   | discover | 只读 | 列出目录内各 agent 的状态：已安装 / 未安装 / 已接入 |
   | check | 只读 | 只运行目录里写死的依赖检查命令 |
   | probe | 只读 | 只握手。结果是枚举：`ok` / `not_installed` / `needs_login` / `missing_dependency` / `handshake_failed` / `timeout` |
   | propose | 只读 | 生成结构化的变更提议，带差异说明 |
   | apply | 写，需要确认凭证 | 执行提议 |
   | set_default、disable、remove、revert | 写，需要确认凭证 | 设默认、停用、移除、撤销 |

3. **托管配置文件**，例如 `data/agents.managed.toml`：
   - 由系统写入，不改用户手写的 `config.toml`。
   - 启动时与 `config.toml` 合并。同一个 id 两边都有时，以 `config.toml` 为准，并在诊断页提示。
   - 写入方式：先写临时文件再改名（原子写），每次保留上一版用于撤销。
4. **运行时热注册与移除。** 接入和停用都不需要重启服务。需要修改 `registry.rs` 和配置加载，属于高风险，单独出方案。
5. **对话内卡片。**
   - 卡片类型：选择卡（单选或多选，带"推荐"标记和说明）、确认卡（"将会发生什么"，详细设置折叠）、引导卡（分步、复制按钮、重新检测）、结果卡（成功 / 失败原因 / 撤销）。
   - 模型只输出符合 schema 的卡片 JSON，由前端组件渲染，**不渲染模型生成的任意 HTML**，以避免注入和样式不一致。
   - 设置页的"Agent 管理"复用同一批组件。
6. **前台意图。**
   - 新增"管理 agent"动作及其槽位：哪个 agent、什么用途、操作类型。
   - 后续流程由代码里的状态机驱动，类似向导。意图不清楚时，弹出选择卡让用户点选，而不是追问。
7. **日志。** 新增事件名并写入 DESIGN.md 第 10 节，例如 `agent.config_proposed`、`agent.config_applied`、`agent.config_reverted`、`agent.probe`，记录变更前后的内容和发起的会话。

### 模型要求

- 常见路径（目录内的 agent）只需要模型做意图分类、枚举选择和短 JSON 填空，与现在前台 router 的工作类型相同，**预期本地小模型可以胜任**。用路由评测样本验证，不凭感觉。
- 开放式排错（例如未知 agent 的启动参数、陌生的报错）不交给小模型硬做。升级给已接入的强 agent（J8），或者把诊断信息交给用户。

### 步骤（每步独立验收；高风险步骤先单独给方案）

- [x] **AG.0 补充自动发现预设**（2026-11-16 用户批准并完成）：`claude`（claude-agent-acp）、`codex-acp`、`cursor`（cursor-agent acp，不认通用名 agent）、`zcode`（zcode-acp-server），均为 coding，追加在原有预设之后。RT-ACPD-01～05（`crates/runtime/tests/acp_discovery.rs`）；证据见 `docs/testing/evidence/ag-0.md`。真实握手需在用户本机验证
- [x] **AG.1 目录元数据与只读接口**（2026-11-16 用户批准并完成；RT-AGCAT-01～09，证据见 `docs/testing/evidence/ag-1.md`）
  - 目录元数据：新增 `crates/agents/src/catalog.rs`，按预设 id 提供显示名、一句话用途、安装步骤（按平台）、登录方式、依赖说明（文字）、文档链接。**不改 `AcpConfig`**，所以不新增 `config.toml` 字段。
  - 依赖检查：第一版**不新增"运行 node --version"之类的子进程**，依赖只以文字说明；缺依赖由握手失败时进程的错误输出推断（见下）。原设计中的 check 接口取消。
  - 握手检测分类：`AcpAgent::probe()` 的返回从"字符串错误"改为"分类 + 原始详情"。规则：
    - 找不到命令 → `not_installed`（不启动进程）
    - 超过 `PROBE_TIMEOUT_SECS`（10 秒）→ `timeout`
    - ACP 错误码 -32000（协议定义的 auth_required）→ `needs_login`
    - 进程非零退出，错误输出末尾含已知的缺依赖特征（例如 `node: No such file`、`requires Node`、`node:sqlite`）→ `missing_dependency`
    - 其余 → `handshake_failed`
    - 详情保留 SDK 提供的错误输出末尾（有长度上限），给专业用户和诊断页看
  - 左下角连接状态继续使用原来的文字结果，行为不变。
  - 新接口：`GET /api/agents/catalog`、`POST /api/agents/probe`（请求体只接受 `{"id"}`，只能检测目录内或已注册的 ACP agent，**不接受任意命令**）。新类型放 `an-core` 并重新生成 TS 类型。
  - 超时、取消与清理：沿用握手的 10 秒超时；HTTP 请求中途断开时检测随之取消，连接释放时 SDK 结束 agent 进程组；同一 agent 同时只做一次检测，全局最多同时 2 个。
  - 不做：前端卡片（AG.3）、任何写入（AG.2）。
  - 用例（实现前先写，见 CASES.md）：RT-AGCAT-01 目录状态（未安装 / 已接入）；02 每个预设都有目录元数据；03 握手正常；04 需要登录（假 agent 返回 -32000）；05 缺依赖（脚本以非零退出并输出 node 相关错误）；06 超时且进程被清理；07 未安装时不启动进程；08 接口只接受 id，未知 id 返回 404；09 检测已注册 agent 后左下角连接状态同步更新
- [x] **AG.2 托管文件、热注册、撤销**（2026-11-17 用户批准并完成；RT-AGCFG-01～14，证据见 `docs/testing/evidence/ag-2.md`）
  - **托管文件** `data/agents.managed.toml`（与数据库同目录），格式沿用现有写法，只多一个 `version`：
    ```toml
    version = 1
    [acp]
    disabled = ["zcode"]            # 停用：自动发现的预设或托管的自定义 agent 不注册
    [[acp.agents]]                  # 托管的自定义 agent，字段与 config.toml 的 [[acp.agents]] 相同
    id = "my-agent"
    command = "/usr/local/bin/my-agent"
    args = ["acp"]
    role = "coding"
    [agents.assign]                 # 托管的默认执行者
    coding = ["cursor"]
    ```
  - **合并规则（启动时和每次修改后相同）**：`config.toml` 永远优先。
    - agent 注册顺序：内置 → Codex → `config.toml` 的 `[[acp.agents]]` → 托管的 `[[acp.agents]]` → 自动发现的预设；同 id 先到先得（与现在一致）。
    - `disabled` 只作用于托管的和自动发现的 agent；`config.toml` 手写的 agent **不能**在对话里停用，提议时直接说明"请改 config.toml"。
    - `[agents.assign]`：`config.toml` 写了的角色以它为准；托管的只填 `config.toml` 没写的角色。对 `config.toml` 已写的角色提议改默认时，同样直接说明原因，不生成提议。
  - **写入**：同一时间只处理一个修改（全局锁）；先写临时文件、刷盘、再改名替换；每次修改前把当前版本存进 `data/agents.managed.history/`，最多保留 10 个版本；撤销 = 恢复上一个版本，可以连续撤销。文件损坏或读不出来时：启动不失败，忽略托管内容并在诊断页报错（`E_AGENT_MANAGED_INVALID`），不覆盖坏文件。
  - **热更新（改 `registry.rs`）**：
    - 新增"注销本机 agent"：只移除本机条目（节点上的不动），执行中的任务继续用手里的引用跑完；排队的任务被唤醒重新挑选，这个角色没人可用时按现有规则报 `E_ROUTE_NO_AGENT`。
    - 新增"设置执行组"：先按现有规则校验（同角色、同类型），不合格整次修改不生效。
    - 后台探测列表从启动时固定改为可增删，探测循环每轮取一次快照；新接入的 agent 立即探测一次。
    - 锁顺序：托管文件锁 → 注册表锁，绝不反过来；注册表锁内不做 I/O。
  - **提议与确认**：
    - 提议类型：接入目录里的预设、接入自定义 agent（只限专业模式，确认卡完整显示将要执行的命令）、设为默认、停用、恢复启用、移除托管的自定义 agent。
    - `POST /api/agents/proposals` 只校验、不写入，返回提议编号、"将会发生什么"的说明、改动前后的托管文件片段和警告；提议 10 分钟过期，只保存在内存里。
    - `POST /api/agents/proposals/{id}/apply` 必须带一次性确认凭证。凭证只发给界面（随提议卡片推送），对话里的模型拿不到，所以模型说"同意"不算数。**边界**：这只能防止系统里的模型自己批准，挡不住本机其他能访问 HTTP 接口的程序——与现有"批准任务"接口相同，DESIGN 第 13 节已注明没有登录鉴权，只监听本机。
    - `POST /api/agents/config/revert` 同样需要凭证（界面上的撤销按钮带着）。
  - **日志**：`agent.config_proposed`、`agent.config_applied`、`agent.config_reverted`、`agent.config_rejected`，记录改动前后的摘要（不含环境变量的值）。
  - **不做**：节点上的配置；改 `config.toml`；自动安装软件；在托管文件里存密钥（`env` 只允许写变量名引用，写入值的提议直接拒绝）。
  - **用例（实现前先写）**：RT-AGCFG-01 接入已安装的预设后立即出现在注册表并被探测；02 设为默认后新任务交给它；03 停用后不再分配，执行中的任务正常完成；04 停用某角色最后一个 agent 时排队任务报 `E_ROUTE_NO_AGENT`；05 撤销恢复上一版本，连续撤销到无版本时报错；06 重启后托管内容仍生效且合并顺序正确；07 `config.toml` 手写的 agent 不能停用、已手写的角色不能改默认；08 不带凭证、凭证错误、提议过期时都不写入；09 托管文件损坏时启动正常、诊断页报错、坏文件不被覆盖；10 自定义 agent 的 env 写了值被拒绝；11 执行组类型不一致的提议被拒绝且注册表不变；12 两个修改同时到达时串行执行，文件不出现半截内容
  - **回滚**：删除或改名 `data/agents.managed.toml` 后重启，即恢复为只看 `config.toml`；代码可直接 revert。
  - **已确认（2026-11-17）**：撤销保留 10 个版本；托管文件里环境变量只允许写变量名引用。
  - **实现时的两处调整**：撤销没有单独的 `/api/agents/config/revert` 接口，改为提议类型 `revert`，走同一个"提议 → 确认"流程（同样需要凭证，接口更少）；停用确认卡的警告只说"排队中的这类任务会失败"，没有给出具体数量（注册表不记录排队数，统计需要查库，留到 AG.3 做卡片时再补）。
  - **停用某角色最后一个 agent（已确认 2026-11-17：允许；不改派；由主 agent 用非专业用户能看懂的话回复）**：
    - general、reviewer 由内置 agent 保底：内置 agent 不在托管范围内，对话里不能停用，只能改 `config.toml`。所以这两个角色始终有执行者。
    - coding 没有内置 agent，可以被停用到一个不剩。**不把写代码的任务悄悄改派给内置 general**：general 只能读写工作目录、不能改代码仓库和跑测试，改派后会交出"看似完成"的错误结果，也违反"不悄悄改派"的原则（`router.rs` 中的说明）。
    - 改为"由主 agent（前台对话）接手回复"：
      1. 派发时发现没有可用的 coding agent：现在是模板文字"这个任务暂时无法派发：……"，改为由前台模型生成回复——说明原因，给出对话里能做的替代办法（例如直接在对话里给出代码或修改思路，供用户自己应用），并附"接入 / 恢复启用 coding agent""撤销刚才的修改"按钮（按钮在 AG.3 实现）。
      2. 已排队的任务因停用而失败（`E_ROUTE_NO_AGENT`）：交付消息本来就由前台模型撰写（Composer），在提供给它的事实里补上"原因是 coding agent 被停用，可以恢复或改在对话里处理"，由它回复用户。
    - 确认卡在停用前写明影响："停用后写代码的任务将没有执行者，排队中的 N 个任务会失败，之后由对话直接回复"。
    - 新增用例：RT-AGCFG-13 派发时没有可用 coding agent，回复由前台模型生成且包含原因和替代办法；14 排队任务因停用失败时，交付消息说明原因和恢复办法
- [x] **AG.3 卡片组件与"助手"页签**（2026-11-17 用户批准并完成；E2E-AGFIRST 等 7 条浏览器用例，证据见 `docs/testing/evidence/ag-3.md`）
  - **入口**：右侧新增页签「助手」（与任务 / 节点 / 诊断并列），列出全部可用和可接入的 agent；首次打开时在对话区顶部显示一次"发现卡"。
  - **四类卡片**（前端组件，按后端返回的结构化数据渲染，不渲染模型生成的 HTML）：
    1. 发现卡：已接入的、已安装可接入的、没安装的（附用途一句话），按钮"接入""看安装步骤""设为默认"；
    2. 引导卡：分步安装说明，每条命令带"复制"按钮，最后是"我装好了，重新检测"（调用握手检测）；
    3. 确认卡：显示提议的"将会发生什么"和警告；"详细设置"默认展开（暂时全部按专业模式），可看到将执行的命令和修改前后的托管文件；按钮"确认""取消"；
    4. 结果卡：成功 / 失败的大白话说明 + 握手检测结果（需要登录、缺依赖等附下一步）+"撤销"按钮。
  - **页签内容**：每个 agent 一行：名称、用途、状态（已接入且连通 / 已接入未连通 / 已安装未接入 / 未安装 / 已停用）、来源（config.toml / 托管 / 自动发现）。config.toml 来源的显示"在 config.toml 中配置"，不提供停用按钮。另有"添加自定义 agent"表单（专业模式）和"撤销上一次修改"。
  - **后端小改**：目录接口每项加上来源和是否停用；列出托管的自定义 agent（目录里只有预设）。只读字段，`an-core` 类型变更会重新生成 TS 类型。
  - **用户属性预留**：前端设置项"使用水平"，默认"专业"，保存在浏览器本地；卡片组件接收这个属性，"普通"模式的展示本次不实现（等用户权限 / 分类时再做）。
  - **不做**：对话里的意图识别（AG.4）；卡片写进会话历史（需要新的消息类型，涉及 `store.rs`，放到 AG.4 一起设计）。
  - **用例（实现前先写，浏览器 E2E）**：E2E-AGLIST 页签列出预设和自定义 agent 的状态与来源；E2E-AGCONNECT 已安装的预设点"接入"→ 确认卡 → 确认 → 结果卡显示已接入和检测结果，任务可以分给它；E2E-AGUNDO 结果卡上点"撤销"后恢复；E2E-AGDISABLE 停用最后一个写代码的 agent，确认卡有警告，之后在对话里让它改代码，得到大白话回复；E2E-AGGUIDE 未安装的显示安装步骤和复制按钮，"重新检测"给出"未安装"的结果；E2E-AGFIRST 首次打开出现发现卡，关掉后刷新不再出现；E2E-AGTOML config.toml 来源的 agent 没有停用按钮
- [ ] **AG.4 对话里管理助手：意图、向导、卡片进历史**（2026-11-17 用户批准；实现完成，RT-AGCHAT-01～09、E2E-AGCHAT、E2E-AGCHOICE 通过，证据见 `docs/testing/evidence/ag-4.md`；**待用户本机评测**：`evals/agents.jsonl` ≥ 96%，且 `evals/routing.jsonl` 不下降，达标后决定是否默认打开开关；2026-11-18 第三轮 R1：agents.jsonl 74/90（82.2%），仍未达标，开关保持关闭；R2～R9 未跑）（2026-11-19：按第三轮错例做了"三步"修改的前两步，RT-AGCHAT-10、11；第三步待用户本机重跑评测，见 DECISIONS 第 44 条）（2026-11-19 复测：84/90、86/90，仍未达 96%，见 DECISIONS 第 59 条）
  - **总开关**：`[conversation] agent_management`，**默认关**。前台判断的 schema 变了会影响所有对话的判断准确率，所以先关着；用户本机评测达标（见"验收"）后再决定是否默认打开。关着时请求和行为与现在完全相同。
  - **意图（模型只做选择题）**：前台判断新增动作 `manage_agents`，附三个字段，全部是枚举：
    - `agent_op`：connect（接入）/ set_default（设为默认）/ disable（停用）/ enable（恢复）/ list（看看有哪些）/ undo（撤销刚才的修改）/ ""；
    - `agent_id`：每轮按当前目录和注册表**动态生成**候选 id，外加 ""（没说是哪个）；提示词里给出"名称 → id"对照（例如 Cursor / cursor-agent → cursor），模型从中选，不能自己编；
    - `agent_role`：coding / general / reviewer / ""。
    - 判断规则插在"跟进进行中的任务"之后、"交给后台"之前：**只有在说"助手本身"时才算**（接进来、以后用谁、停掉、有哪些、改回去）；"用 Cursor 帮我改这个函数"是让它干活，仍按原规则交给 coding；"Cursor 和 Claude Code 哪个好"是提问，直接回答。
  - **向导（全部是代码，不调用模型）**：
    - list → 发现卡（每次现查，解决 AG.3 发现卡内容不实时的问题）；
    - connect / disable / enable / set_default / undo，且信息齐全 → 直接生成提议，回复一张确认卡；
    - 缺 agent_id（例如"帮我接个写代码的助手"）→ **选择卡**：按 agent_role 列出候选，用户点选后生成确认卡；不追问文字；
    - 提议被拒（config.toml 已写、已经接入等）→ 用大白话回复原因和替代办法；
    - 要接入的助手没安装 → 引导卡（安装步骤 + 重新检测），装好后可以直接点"接入"。
  - **卡片写进对话历史（改 `store.rs`）**：
    - `messages` 表补一列 `card_json`（可空，旧数据为 NULL），沿用补列迁移的写法；`Message` 增加 `card` 字段（结构化，`an-core` 定义并导出 TS 类型）。
    - 卡片消息的 `content` 只存一句大白话摘要（例如"已生成确认卡：接入「Cursor CLI」，等你确认"），**送给模型的历史只用 `content`**，卡片数据（含确认凭证）不进模型上下文。
    - 用户在卡片上确认后，后端在同一会话里追加一条结果卡消息，并把原确认卡标记为"已确认 / 已过期"；刷新页面后卡片和状态都还在。
    - 边界：凭证会存在本机数据库里，本机能访问 HTTP 接口的程序都能读到（与现在"没有登录鉴权、只监听本机"的边界相同）；系统里的模型拿不到它（不在模型上下文里，模型也没有发 POST 请求的工具）。
  - **评测（用户本机跑）**：新增 `evals/agents.jsonl`，**90 条：正例 54、反例 36**。
    - 正例：5 种操作（接入 / 设默认 / 停用·恢复 / 查看 / 撤销）× 口语、中英混写、错别字、简称、间接说法；反例：提到助手名字但是让它干活、比较和提问、安装方法类提问、与"跟进任务"容易混的说法。标注口径写在文件开头。
    - 检查项：动作、`agent_op`、`agent_id` 都对才算对；门槛 **≥ 96%**（最多错 3 条）；同时原有 `evals/routing.jsonl` 准确率不得低于打开开关前（同一版本代码、同一模型各跑一次）。
    - `an-eval` 增加这三项检查；`--set conversation.agent_management=true` 一类的开关只在内存里覆盖，不改配置文件。
  - **用例（实现前先写）**：
    - Runtime：RT-AGCHAT-01 开关关闭时请求与行为不变；02 "把 Claude Code 接进来"生成确认卡消息，`content` 是大白话、卡片里有提议；03 没说是哪个 → 选择卡，候选按角色过滤；04 config.toml 里的 agent 要停用 → 大白话拒绝；05 送给模型的历史不含卡片数据和凭证；06 确认后同一会话追加结果卡、原确认卡标记已确认；07 提议过期后卡片显示已过期；08 旧库自动补 `card_json` 列且可重复打开；09 模型给的 agent_id 不在候选里 → 按格式错误重试（与现有业务校验一致）。
    - 浏览器：E2E-AGCHAT 在对话里说"把 Claude Code 接进来"→ 对话里出现确认卡 → 确认 → 对话里出现结果卡；刷新后仍在。E2E-AGCHOICE 说"帮我接个写代码的助手"→ 选择卡 → 点选 → 确认卡。
  - **不做**：普通模式的展示；节点上的助手；按任务临时指定助手（"这次用 Cursor 做"）——现在的设计是按角色选默认，单次指定另行设计。
  - **回滚**：关掉 `agent_management` 即恢复原行为；`card_json` 列可留着不用（旧代码读不到它也不影响）。
- [x] **AG.5 助手检测失败时的排查：规则库 → 本机体检 → 诊断包 → 外部助手（逐次同意）**（第 1、2 层 2026-11-17 完成：RT-AGDIAG-01～04、06，E2E-AGDIAG；第 3、4 层 2026-11-18 完成（经 DLP，用模拟 DLP 服务验证）：RT-AGDIAG-05、07、08、10～12，RT-DLP-01～06，E2E-AGHELP；证据见 `docs/testing/evidence/ag-5.md`。待办：真实 dlp-egress 接入验收、真实助手当帮手的本机验收 J8；这次不做的两项见 DECISIONS 第 13 条）（方案待批准，2026-11-17；用户确认新方向，并要求外部助手排查一并考虑、每次先展示将发送的完整内容并逐次同意）
  - **第 1 层：已知问题规则库（确定性，不调用模型）**
    - 目录元数据里给每个预设加"已知问题"，另有通用规则。每条：触发条件（检测分类 + 错误输出里的特征）、大白话标题和解释、修复步骤（可复制命令）、修好后"重新检测"。
    - 首批规则：未登录 / 登录过期（Claude Code、Codex、Cursor）；Node 版本过低或找不到 node（claude / codex 适配器、zcode-acp-server 要求 Node ≥ 22）；缺 ZCode 凭证文件；**服务的 PATH 与终端不一致**（`util.rs` 注释已记录"从桌面应用或服务方式启动时 PATH 往往不完整"）；参数不对、没进 ACP 模式（握手超时 / 失败）；首次用 npx 启动下载慢（超时）。
    - 规则随代码走 PR 维护；每条规则至少一个用例。
  - **第 2 层：本机体检（只运行写死的只读命令）**
    - 服务进程能否找到命令 vs 登录 shell 能否找到（用写死的脚本让登录 shell 打印 PATH，在两份 PATH 里分别查找；**只对目录里的预设命令做**，用户自定义的命令不做这项，避免把用户输入拼进命令）。
    - `node --version`：只对目录里写明需要 Node 的助手运行。
    - 凭证文件**是否存在**（路径写在目录里，例如 `~/.zcode/v2/config.json`）：只看存在与否，**绝不读取内容**。
    - 每条命令 5 秒超时，超时结束整个进程组；不接受用户或模型提供的任何参数。
  - **第 3 层：诊断包（脱敏，用户自己决定去向）**
    - 内容：助手名称、启动命令和参数、检测分类、错误输出末尾、体检结果、操作系统和架构、AgentNexus 版本。
    - 脱敏：家目录换成 `~`，用户名换成 `<user>`，环境变量只保留名字，主机名去掉。
    - 界面完整显示 + "复制"按钮；系统不往外发。
    - 规则都没命中的报错，记录脱敏后的特征（`agent.diagnose_unmatched`），方便以后补规则。
  - **第 4 层：让已接入的助手帮忙查（每次先预览、逐次同意）**
    - 帮手：已接入且已连通的 ACP 助手，排除出问题的那个。
    - **预览**：系统先生成"将发送的完整内容"（第 3 层的脱敏诊断包 + 给帮手的说明文字，一字不差），连同目的地（"将发给 Claude Code；它会把内容发给它使用的模型服务"）展示给用户。
    - **同意**：用户点"同意发送这一次"后才发送。同意凭证一次有效，绑定这份内容的摘要；内容和预览不一致、凭证用过或过期（5 分钟）都拒绝。没有"以后都同意"的选项。
    - **运行**：用帮手的配置另起临时实例，权限"全部拒绝"，空的临时工作目录，不进任务队列；单次 120 秒，全局同时 1 个；结束或超时都结束进程组、删临时目录。
    - **输出**：大白话结论 + 步骤；如果给出固定格式的修改请求，走现有提议校验生成确认卡，用户确认才生效；不合格只显示文字。
    - **记录**：`agent.diagnose_sent` 记目的地、内容摘要和长度，不记内容本身。
    - 边界：权限"全部拒绝"拦不住帮手不经请求直接用自己工具的操作（DESIGN 第 13 节）；发出去的内容由帮手和它的模型服务处理，超出本系统控制，这正是要逐次预览和同意的原因。
  - **接口**：`POST /api/agents/diagnose {"id"}`（规则 + 体检 + 诊断包，不外发）；`POST /api/agents/diagnose/preview {"id","helper"}`（返回完整待发内容、目的地、同意凭证）；`POST /api/agents/diagnose/send {"consent_id","consent_token"}`。从对话卡片发起时，结论写回会话。
  - **用例（实现前先写）**：
    - RT-AGDIAG-01 错误输出含 node 缺失特征 → 命中规则，给出大白话原因和修复命令；02 服务 PATH 找不到、登录 shell 能找到 → 判为 PATH 不一致并给出修复办法；03 只对需要 Node 的助手运行 `node --version`，命令超时不卡住；04 凭证文件只判断是否存在，文件不可读时仍判为"存在"且不读取内容；05 诊断包脱敏：家目录、用户名、环境变量值、主机名都不出现；06 规则都不命中 → 没有结论、提供诊断包、记录 unmatched 特征；07 预览返回的内容与实际发送的完全一致；不带同意、凭证错误、凭证重复使用、过期都拒绝且没有启动帮手；08 发送时帮手以"全部拒绝"运行在空临时目录，它的权限请求被拒绝，结束后临时目录已删除；09 帮手输出合法修改请求 → 确认卡，不合法 → 只有文字；10 超时 → 大白话错误、进程已结束；11 同时第二次发送 → 提示稍后再试；12 选出问题的那个或未连通的助手当帮手 → 409。
    - 浏览器：E2E-AGDIAG 检测失败 → 显示规则结论和修复命令 → 打开诊断包可复制 → 选帮手后看到完整预览和目的地 → 点同意 → 显示排查结论。

- [ ] **AG.6 端到端验收**：J1–J8 的流程已有浏览器 E2E（模拟助手）；真实助手的验收由用户在本机按 `docs/testing/AG6_ACCEPTANCE.md` 执行，J8 待 AG.5 完成后补验

### 后续安排（2026-11-17 用户确认）

1. **先收尾 AG**：AG.4 在用户本机评测（`evals/agents.jsonl` ≥ 96%、`routing.jsonl` 不下降）并决定是否默认打开；AG.6 按验收清单在本机走一遍。
2. **同时做 D1 接口约定**：外发脱敏工具（`tools/dlp-egress/`，Python + stdio MCP，`egress_evaluate` / `egress_restore` / `egress_revoke`，SQLite 密钥库 + 本机密钥，配合式而非不可绕过）**由用户实现**，稍后告知调用方式；Rust 侧的期望写在 `docs/dlp/CONTRACT.md`（草案）。
3. **然后做 AG.5**：第 1 层（规则库）、第 2 层（本机体检）不外发，不等 D1；第 3 层（诊断包）、第 4 层（外部助手排查）改为通过 DLP 脱敏，D1 定稿后再做。DLP 不可用时第 4 层一律不发。
4. **已确认的原则：按用途区分处理**。排查、问答做可逆匿名化；写代码类只拦密钥和凭证、不做替换；还原只用于给用户看的内容，不用于写进文件或仓库的内容。

## D 外发脱敏（DLP）

- [x] **D1 接口约定**（2026-11-18 定稿，`docs/dlp/CONTRACT.md`）：以 `tools/dlp-egress/docs/INTERFACE.md` v0.1 为基础；用户确认 9 项建议全部同意（统一返回外壳、`task_id` 由编排器给、`channel` 枚举含 `agent`、`request_id`、暂不做 commit 由 AgentNexus 绑定预览与发送、还原只在本机、256 KB 上限、`api_version`、结构化返回 + output schema），两处缺口按建议补（新增 USERNAME / HOSTNAME / IP / FILE_PATH 类型并由 Rust 先做确定性处理；写代码类用 `profile: secrets_only` 目的地）。工具一侧的改动清单见 CONTRACT 第 8 节；Rust 侧用模拟 MCP 服务写 RT-DLP 用例
- [ ] **D2 外发出口清单**：盘点所有会把数据发出本机的地方（云端模型后端、外部 ACP 助手、联网搜索 / 抓取、AG.5 第 4 层、节点、A2A），逐个标明能否接 DLP、接在哪里
- [ ] **D3 云端模型出口接 DLP**：部署方案 B（General / Reviewer 用云端模型）时，`an-llm` 发请求前过 DLP、回复还原后再给用户看；写代码类任务按"只拦密钥"处理（改 `an-llm`，不改编排器；需单独出方案）
- [ ] **D4 外发记录**：每次外发一条记录（目的地、摘要、命中计数、决定），界面可查看、可撤销映射；新增数据表属于 `store.rs` 高风险改动，先出方案
- [ ] **D5 "不可绕过"设计评审**：统一出口网关、CI 禁止其他 crate 直接发网络请求、外部 agent 子进程靠系统层代理或沙箱；只出设计，写明能拦住和拦不住的部分

### 积压的小事

- `host_guard` RT-HOST-02 偶发 `ConnectionReset`（全量负载下），修掉对连接关闭时序的依赖
- PR 的 CI 不在新提交上触发，原因待查
- 推迟项：普通模式界面（前提是用户身份 / 登录）、节点上的远程配置、"这次用 Cursor 做"的按任务指定助手

### 待细化

1. ~~首次启动时是否主动弹出发现卡~~（已确认 2026-11-16：**是**，首次启动时主动弹出发现卡）
2. ~~普通 / 专业模式怎么切换~~（已确认 2026-11-16：**暂时全部按专业模式**展示；预留用户属性（例如用户的"使用水平"），默认值为专业，未来做用户权限或分类时再启用普通模式。卡片组件按两种模式设计，但只实现专业模式的展示）
3. ~~AG.4 路由评测的样本数和准确率门槛~~（已确认 2026-11-16）：新增 **90 条**样本，**正例 54 条（60%）、反例 36 条（40%）**。
   - 正例：接入 / 设默认 / 停用 / 查看 / 撤销 5 种操作，覆盖口语、中英混写、错别字等说法。
   - 反例：提到 agent 名字但不是要配置，例如"用 Cursor 帮我改这个函数"（应交给 coding）、"Cursor 和 Claude Code 哪个好"（应直接回答）。
   - 门槛：逐条判定"动作 + 目标 agent + 操作类型"全部正确的比例 **≥ 96%**（90 条最多错 3 条）；同时原有 `evals/routing.jsonl` 的准确率不得下降。
   - 用途：AG.4 的验收门槛和以后改提示词 / 换模型时的回归检查，不用于微调。
4. ~~托管文件~~（已确认 2026-11-16，按推荐）：`data/agents.managed.toml`，格式与 `[[acp.agents]]` 相同；启动时与 `config.toml` 合并，同 id 以 `config.toml` 为准并在诊断页提示；先写临时文件再改名，保留上一版用于撤销。**第一版不覆盖节点**：节点沿用自己的自动发现（已包含 AG.0 新预设），远程配置以后单独设计。
5. ~~HTTP 接口~~（已确认 2026-11-16，按推荐）。所有写操作先生成"提议"再执行，写入口只有 2 个：

   | 方法 | 路径 | 读 / 写 | 作用 |
   |---|---|---|---|
   | GET | `/api/agents/catalog` | 只读 | 目录内每个 agent 的状态与安装、登录说明 |
   | POST | `/api/agents/probe` | 只读 | 握手检测，返回分类结果 |
   | POST | `/api/agents/proposals` | 只读 | 生成变更提议（接入 / 设默认 / 停用 / 移除），不写入 |
   | POST | `/api/agents/proposals/{id}/apply` | 写 | 执行提议，必须带界面点击确认生成的一次性凭证 |
   | POST | `/api/agents/config/revert` | 写 | 撤销最近一次修改 |

   与现有接口一样只允许本机访问（Host 防护覆盖）。

## 待用户确认

1. ~~M2 的第三方依赖~~（已确认：核心 ddgs + httpx；trafilatura、mcp 为可选安装）
2. M6 的压测门槛和话题集
3. 用 35B 作评委打分是否可接受（会占用 8200 槽位）
4. ~~M4.3 按 `docs/DESIGN.md` 第 9.6 节接入编排器~~（#216 方案批；实现卡 WP4 / T-76）
5. ~~M7 是否排在 M3 之前 / 统一流式 / 槽位数~~（已确认：提前并改名 pre-M3；统一流式；35B 槽位 5→6 见第 6 项；9B 下线）
6. ~~前台借用后台槽位~~（已确认 2026-11-05：**不借用**，改为 6 槽位 = 前台 2 + 后台 4；`borrow_idle` 默认 false）
7. ~~pre-M3.5 怎样固定 pi 的槽位~~（已确认 2026-11-05：选 A，pi 扩展 + 环境变量 `AN_LLM_SLOT`；其他 coding agent 以后各自适配，通用代理方案 C 留到连接器设计评审时再议）
8. ~~pre-M3.9 关闭思考对比实验~~（已确认 2026-11-05：前台结构化调用 `enable_thinking=false`，**必须用评测集确认准确率不降**才采用。同日结果：95 条从 85.3% 降到 76.8%，不采用，开关默认关闭）
9. ~~pre-M3.1 配置设计~~（已确认 2026-11-05：`[backends.<名>]` + `[routing]`、`kind = llama_cpp | openai`、密钥只读环境变量、无 `[backends]` 沿用 `[llm]`；`router` 归前台）
10. ~~部署 B 的云端边界~~（已确认 2026-11-05，并补充了能力扩展要求，见 pre-M3"能力扩展约束"）
11. ~~DLP D1 接口定稿~~（已确认 2026-11-18：9.5 commit D1 不做，其余同意；见 `tools/dlp-egress/docs/INTERFACE.md` 第 9 节）
12. ~~DLP 外发检查必经化方案~~（已确认 2026-11-18：第一、二阶段一起做；代码默认 off、部署先 audit；云端 LLM 要支持）
13. ~~1000 条模拟测试集能否作为开发集~~（已确认 2026-11-18：可以；见 `docs/DECISIONS.md` D-014。正式验收需另备一份未公开的人工测试集）
14. ~~还原后的模型输出能否写入文件；写代码类内容是否只拦密钥~~（已确认 2026-11-18：还原只用于本机，含本机文件；放宽按目的地不按用途，新增 `contracted` 等级；见 `docs/DECISIONS.md` D-016）

## 已知问题

- llama.cpp `0.6.0-dev`：非流式请求断开后不取消生成（见 pre-M3 实测），升级后用 `scripts/probe_llama_cancel.py` 复测

- pi 的 Slack 扩展 `@arvoretech/pi-slack-bridge` 偶发崩溃（exit 1），按要求暂不关闭
- Codex / opencode 的 GLM 额度在 2026-11-06 17:15 重置前会返回 429
- `~/.config/opencode/opencode.json` 有明文 Slack token 和 DeepSeek key，建议改成环境变量

## MOM 独立模拟流程

按用户授权新增主 Agent、公告板双视图、S1 多扰动生产和 S2 客诉 Mock 流程；不替代上面的通用代理里程碑。实施、运行及测试见 [MOM 实施说明](mom/IMPLEMENTATION.md)，真实能力缺口统一见 [Mock 清单](mom/MOCK_REGISTER.md)。

## 工程验证体系

基于远端 929301a 审查 Feature Map 与端到端验证方案，设计见 `docs/testing/DESIGN.md`，实施步骤见 `docs/testing/PLAN.md`，先定义用例再实现验证基础设施。验证基础设施阶段不包含 M4.3 或 MOM 业务开发；后续已合入模板校验和 MOM 独立模拟，分别见功能地图与 MOM 实施说明。验证基础设施的实际结果见 `docs/testing/RESULTS.md`。

## DLP 外发脱敏（dlp-egress）

按《AgentNexus 统一外发脱敏服务：技术设计与验证方案 v0.1》实施。工具在 `tools/dlp-egress/`，使用说明见其 README。

### 已完成

| 编号 | 内容 | 证据 |
|---|---|---|
| DLP-0 | MVP：识别（Presidio + 规则 + 主数据 + detect-secrets，GLiNER 可插拔）、策略、Token Vault、保真校验、stdio MCP 三个工具、CI job | PR #88（2026-11-18 合并）；700 条与 36 条留出集评测见 `tools/dlp-egress/bench/results/SUMMARY.md` |
| DLP-1 | 调用接口说明（供 D1 接口定稿） | `tools/dlp-egress/docs/INTERFACE.md` |
| DLP-2 | 本地测试指南（含 GLiNER 评测步骤）；评测脚本支持 `--gliner-model` | `tools/dlp-egress/docs/LOCAL_TEST_GUIDE.md` |
| DLP-3 | 测试集样本要求、标注规范、模板、校验与转换脚本 | `tools/dlp-egress/docs/ANNOTATION_GUIDE.md`、`bench/templates/annotation_template.csv`、`bench/convert_annotations.py` |
| DLP-4 | 外发检查必经化方案（已批准） | `docs/mcp/DLP_EGRESS_ENFORCEMENT_PLAN.md` |
| DLP-5 | D1 接口定稿实现：统一外壳 + output schema、request_id、通道枚举（含 agent）、256 KB 上限、恢复只允许 local_ui | `tools/dlp-egress/docs/INTERFACE.md`；`tests/test_d1_interface.py` |
| DLP-6 | 必经化第一阶段（工具调用守卫）与第二阶段（云端 LLM 检查），默认 off | `crates/agents/src/egress.rs`、`crates/llm/src/egress.rs`；RT-EGR-01～16；`docs/mcp/DLP_EGRESS_DEPLOYMENT.md` |
| DLP-7 | 1000 条模拟测试集（AI 生成，不入库）基线评测 | 带主数据：实体 F1 0.743、决策准确率 0.848、危险放行 141、凭证漏放 152/200；无词典：F1 0.477、准确率 0.768。未据此调参 |
| DLP-8 | 1000 条作为开发集（70/30 拆分）的第二轮规则改进；评测口径修正；数据质量评估；决策记录 | 验证 30%：危险放行 39→0、凭证漏放 24→0、准确率 0.854→1.000（带名单）/ 0.784→0.952（无词典）；700 条与留出集无变化。`tools/dlp-egress/docs/DEV_SET_REVIEW.md`、`docs/DECISIONS.md` |
| DLP-9 | gold-v3 改作开发集（D-018）的第三轮规则改进：机密短语按密级标记识别、谈判底线概念、通过率指标、普通词误报修复 | gold-v3 验证 302 条：危险放行 70→12、凭证漏放 0、准确率 0.738→0.960（带名单）/ 0.715→0.934（无词典）；700 条、v1、留出集无变化。`DEV_SET_REVIEW.md` 第 3 节 |
| DLP-10 | GLiNER 本地评测（T3）与调整：默认只用名称类标签（D-019）；部署默认关闭、按需开启（D-020） | 用户本地 J-0.5（口径 B）：过度拦截 23→0，客户 / 人名召回 0.81 / 0.93，P95 105 ms。`DEV_SET_REVIEW.md` 第 3.7 节 |

### 进行中（等外部输入）

- [ ] 本地测试：T3（GLiNER）已完成（DLP-10）；外发检查真实部署（T4）待执行
- [ ] 部署：先 `audit` 运行，按部署说明第 3 节复核后再决定是否切换 `enforce`
- [ ] 人工编写的未公开测试集（≥ 300 条，见 `DEV_SET_REVIEW.md` 第 1.4 节建议），作为上线验收依据

### 待补项（后续再做，按建议顺序）

1. **识别能力**（模拟测试集暴露的问题，优先）：无密级标记的机密信息（需语义模型）、凭证上下文多样性、无词典的人员 / 厂区 / 项目；
   以及 GLiNER 人名单独阈值（如 0.7）的评测（D-020 影响项）
2. `egress_commit` 接口：绑定载荷哈希、目的地、有效期、幂等键，防止 TOCTOU（设计文档第 7 节）
3. 人工审批流：REVIEW → `NEEDS_HUMAN` → 审批后执行；放开 MCP `external_write`；编码 agent 派发前检查；
   新增目的地信任等级 `contracted`（已签约处理方：凭证拦截、机密转人工、标识符原样，D-016）（必经化方案第三阶段）
4. 附件与文件解析：DOCX 隐藏批注、XLSX 隐藏表与公式、PDF 文本层、图片 EXIF、压缩包、Base64（设计文档 3.1、9.3 节）
5. 外部响应扫描：外部返回内容进入 Agent 上下文前的检查与安全恢复
6. Vault 接 KMS（envelope encryption）与多实例共享存储；密钥轮换与备份恢复测试
7. ~~载荷大小上限与超限策略~~（D1 已实现：256 KB，超出 BLOCK）
8. 网络层兜底：出站代理白名单与部署检查脚本（必经化方案第四阶段）
10. DLP 审计日志落盘：由 AgentNexus 拉起时 DLP 的 stderr 不保存，DLP 侧 `dlp.evaluate` 日志目前看不到
9. 重识别风险：稀有指标组合、跨请求关联的评估与缓解（设计文档第 11 节第 8 项）

## 系统打通与整体场景 E2E

目标与工作包顺序见 [INTEGRATION_PLAN.md](INTEGRATION_PLAN.md)（WP1 方案已确认，决定 56–58、60）。  
**产品主轴**（2026-11-20 确认）：直接做组织级 [AI Desktop V1.7](ai-desktop/DESIGN.md)；A1 一次换壳；缺口见 [ai-desktop/GAPS.md](ai-desktop/GAPS.md)；Mock 开发与取代见 [ai-desktop/MOCK_REGISTRY.md](ai-desktop/MOCK_REGISTRY.md)。原 WP1/运营为桌面内能力（INTEGRATION_PLAN §0），不做双轨。  
产品前门与 DES/生产统一契约见 [mom/WORLD_ADAPTER.md](mom/WORLD_ADAPTER.md)、[mom/WORLD_ADAPTER_PLAN.md](mom/WORLD_ADAPTER_PLAN.md)（决定 61；DES-31/32 已确认）。缺口依据见 [SYSTEM_GAPS.md](feature-map/SYSTEM_GAPS.md)。

### AI Desktop 进度（A→B→C→D）

- [x] **A0 追溯与用例登记**（2026-11-20）：`TRACEABILITY.md`；E2E-ADNAV/ADLAYOUT 入 CASES/features.json
- [x] **A1 一次换壳**（2026-11-20）：默认「我的 AI 桌面」三区；工作区 S2/S3；会话/运营为壳内模块；SMT-03 Mock；证据 `testing/evidence/ai-desktop-a1.md`
- [x] **A2 草稿与上下文作用域**（2026-11-20）：Task 草稿隔离、延迟发送/迟到回执、作用域与关联审计；E2E-ADDRAFT/ADSCOPE；证据 `testing/evidence/ai-desktop-a2.md`
- [x] **A2.1 阅读锚点与执行卡展开**（2026-11-20，运营频道优先）：按 Conversation 恢复首条可见 `Message.id`；工作区执行展开按 Task 持久化；E2E-ADREAD；证据 `testing/evidence/ai-desktop-a2.1.md`
- [x] **A3 证据与历史面板**（2026-11-20）：侧栏证据栈（列表/预览/来源）+ 历史筛选/固定/关注；E2E-ADEVID/ADHISTORY；证据 `testing/evidence/ai-desktop-a3.md`
- [x] **A4 助理、设置、键盘与响应式**（2026-11-20）：SettingsPanel + profileStore；E2E-ADPROF/ADINPUT；证据 `testing/evidence/ai-desktop-a4.md`
- [x] **A5.1 S1 + Attention Mock**（2026-11-20）：E2E-ADASK、E2E-ADATTN；证据 `testing/evidence/ai-desktop-a5.1.md`
- [x] **A5.2 审批版本 + Run 恢复 Mock**（2026-11-20）：E2E-ADAPPR、E2E-ADRESUME；证据 `testing/evidence/ai-desktop-a5.2.md`
- [x] **A5.3 移动语音 / 跨端 Mock**（2026-11-20）：E2E-ADVOICE、E2E-ADHAND；证据 `testing/evidence/ai-desktop-a5.3.md`
- [x] **A5.4 受理回执 Mock**（2026-11-20）：E2E-ADACCEPT；证据 `testing/evidence/ai-desktop-a5.4.md`（真实可靠受理仍待 B1）
- [x] **A5 整体**（2026-11-20）：M1–M6 Mock 贯通收口；`desktop.spec.ts` 15/15；证据 `testing/evidence/ai-desktop-a5.md`（B1 真实受理等仍按 MOCK_REGISTRY）
- [x] **B1 可靠受理**（2026-11-20）：`/api/desktop/v1/.../requests` + store 幂等；RT-ADACCEPT-01～04；证据 `testing/evidence/ai-desktop-b1.md`
- [x] **T-61 受理面板接真**（2026-11-22）：AcceptMockPanel → B1 HTTP；E2E-ADACCEPT 真实路径；证据 `testing/evidence/ai-desktop-t61-accept.md`（丢回执为客户端夹具）
- [x] **B2 Run SSE / 断线重放**（2026-11-20）：`GET /api/desktop/v1/events?after=`；store 会话游标；RT-ADREPLAY-01～05；证据 `testing/evidence/ai-desktop-b2.md`（不改 orchestrator）
- [x] **T-64 Resume 面板接 B2 SSE**（2026-11-22）：ResumeMockPanel → `/events`；E2E-ADRESUME 真实路径；证据 `testing/evidence/ai-desktop-t64-resume.md`
- [x] **T-70 preferences 面板接 B3**（2026-11-22）：profileStore → `GET/PATCH /preferences`；E2E-ADPROF 真实路径；证据 `testing/evidence/ai-desktop-t70-preferences.md`
- [x] **T-71 记忆列表接服务**（2026-11-22）：`GET /memories` 夹具权威 + SettingsPanel 列表/详情；E2E-ADMEM；证据 `testing/evidence/ai-desktop-t71-memory-list.md`
- [x] **T-72 记忆纠错/撤回写路径**（2026-11-22）：PATCH/DELETE 夹具 + UI；E2E-ADMEMW；证据 `testing/evidence/ai-desktop-t72-memory-write.md`
- [x] **T-73 已读跨端接服务**（2026-11-22）：`assistant/messages` 读状态夹具 + 面板；E2E-ADXR / RT-ADXR；证据 `testing/evidence/ai-desktop-t73-read-cross.md`
- [x] **T-74 真机 mic 接入方案**（2026-11-23，**仅文档**）：[ai-desktop/MIC_REAL_PLAN.md](ai-desktop/MIC_REAL_PLAN.md)；#225 合入视为批准
- [x] **T-75 真机 mic 首刀**（2026-11-23）：Web Speech/Harness ASR + fake device → `/voice/*`；E2E-ADMIC-01～04；证据 `testing/evidence/ai-desktop-t75-mic-real.md`
- [x] **T-76 可选远端 ASR**（2026-11-23）：remote-stub/remote 适配器 + egress 登记；E2E-ADASR-01～02；证据 `testing/evidence/ai-desktop-t76-remote-asr.md`（真钥另验）
- [x] **T-77 双设备 D01**（2026-11-23）：双 browser context；E2E-ADD01-01～03；证据 `testing/evidence/ai-desktop-t77-dual-device.md`（第二物理机另验）
- [x] **T-78 记忆持久化表**（2026-11-23）：`desktop_memories` + Store 权威；RT-ADMEM-01～07；E2E-ADMEM/ADMEMW；证据 `testing/evidence/ai-desktop-t78-memory-persist.md`
- [x] **T-81 记忆持久化验收探针**（2026-11-23，主线 #1:1）：RT-ADMEM-08 库间隔离 / 09 全撤回重启不重播种（对 T-78 实现的回归守卫；9/9 绿）；证据 `testing/evidence/ai-desktop-t81-mem-acceptance.md`
- [x] **T-82 首页卡接真实快照**（2026-11-23，主线 #1:1）：`GET /api/desktop/v1/snapshot` 三区读模型（我的工作/Agent 工作=真实任务、为你关注=Attention；store 零改动）；RT-ADSNAP-01～04；`desktop.spec` 32/32（31+ADHOME）；证据 `testing/evidence/ai-desktop-t82-home-snapshot.md`
- [x] **T-86 draftStore 上云**（2026-11-23，主线 #1:1）：`desktop_drafts` 表 + `GET/PUT/DELETE /drafts/{kind}/{id}`（乐观版本；发送后按 sent_version 清空）；本地缓存镜像防抖同步，409 以服务端为准；RT-ADDRAFTS-01～04；证据 `testing/evidence/ai-desktop-t86-drafts-cloud.md`
- [x] **T-93 汇合只建一次（H3 修复）**（2026-11-24，主线 #4:1；R-20261124 派工 FIX-B）：`store.insert_join_if_absent` 原子插入 + `try_join` 改用（未插入不排队/不交付）；RT-TPL-17（400 轮三分支并发收尾）先 Red 后 Green——修复前 3 跑 2 挂（dup join 率合审查 1/40）、修复后 4×400 全绿；L2（方案 `decisions/2026-11-24-review-h1-h4-fix-plan.md` 已批，PR #285）
- [x] **T-87 NexusOps 真实厂写方案**（2026-11-23，主线 #1:1，**仅文档**；#1 已发号）：桌面审批网关经 World Adapter Propose/Execute/Confirm 写 DES；§三问已确认（① DES 仿真 ② 质量处置→维修工单 ③ approval 新增 execution_ref 列）；方案 [ai-desktop/NEXUSOPS_REAL_WRITE_PLAN.md](ai-desktop/NEXUSOPS_REAL_WRITE_PLAN.md)；决定 `decisions/2026-11-23-nexusops-real-write-plan.md`；实现卡待开
- [x] **T-88 首页与旧壳整治**（2026-11-23，主线 #1:1）：拆旧顶栏页签/右侧四-tab/agent 诊断列表（A1 欠账）；助手管理与发现卡迁设置-连接与能力；首页去配置链接行/横幅/文案；测试注入改 API；RT-ADHOME-01；证据 `testing/evidence/ai-desktop-t88-home-shell-cleanup.md`
- [x] **T-95 夹具门控与事件去重**（2026-11-24，主线 #1:1，FIX-C/H4）：Resume 夹具事件改 new_id；`write_events` 改 INSERT OR IGNORE（E2，重复编号打 W_ 日志）；`desktop.test_fixtures` 门控夹具路由；RT-FIXC-01/02；证据 `testing/evidence/ai-desktop-t95-fixture-gate.md`
- [x] **T-96 助理消息已读持久化**（2026-11-24，主线 #1:1）：T-73 夹具→`desktop_assistant_messages`/`desktop_assistant_read_ids` 两表（新库播种）；RT-ADXR-05 同库重启持久 / 06 库间隔离；证据 `testing/evidence/ai-desktop-t96-assistant-reads-persist.md`
- [x] **T-99 关联审计上云**（2026-11-25，主线 #1:1）：TaskLinkAudit localStorage→`desktop_task_link_audits` 表 + `GET/POST /tasks/{id}/link-audits`；RT-ADLAUD-01～04；证据 `testing/evidence/ai-desktop-t99-link-audit-cloud.md`
- [x] **B3 关联持久 + 基础配置**（2026-11-20）：ConversationTaskLink + preferences；RT-ADLINK-01～04、RT-ADPREF-01～03；证据 `testing/evidence/ai-desktop-b3.md`（E2E-ADSCOPE/ADPROF Mock 仍保留）
- [x] **C1 证据 ACL**（2026-11-20）：`desktop_evidence` + grants；RT-ADACL-01～05；E2E-ADSOURCES 真实 HTTP；证据 `testing/evidence/ai-desktop-c1.md`
- [x] **C2 动作网关 + Attention**（2026-11-21）：desktop_approvals + attention；RT-ADAPPR-01～05、RT-ADATTN-01～02；E2E-ADAPPR/ADATTN 真实 HTTP；证据 `testing/evidence/ai-desktop-c2.md`
- [x] **D 语音/跨端服务权威**（2026-11-21）：fixture 媒体 + store/API；RT-ADVOICE-01～04、RT-ADHAND-01～03；E2E-ADVOICE/ADHAND 真实 HTTP；证据 `testing/evidence/ai-desktop-d.md`（真机 mic/双设备另卡）

### World Adapter 交付硬约束（DES-32，用户确认）

1. 先快速搭建完整前端（含 **DES 仿真实验** 与 **AI 桌面运营频道**，决定 62）。
2. 每个里程碑前端可走完全流程；未就绪后端用 Mock；初期即可 E2E/集成测试；E2E = Feature Map + Playwright。
3. 必须有 Mock 开发与取代计划（WORLD_ADAPTER_PLAN §4，含「实验控制与消息」）。
4. 回归严格覆盖 WA-01～08、UI01～16、**DES-UI-01～06**；合入前每条有可执行断言。

### World Adapter 里程碑（设计已确认；M0/M1/M2 已准出，M3 生产只读进行中）

- [x] **M0-0** 冻结 DES-UI 用例登记（`E2E-DESTRIAL`～`E2E-DESLOOP`；[mom/WA_M0_TASKS.md](mom/WA_M0_TASKS.md)；证据 `testing/evidence/wa-m0-0-red.md`）
- [x] **M0-1** 协议/实验 Mock HTTP（`/api/world/mock`；RT-WA-01～08；证据 `testing/evidence/wa-m0-1.md`）
- [x] **M0-2** DES 仿真实验前端（配置/试跑/正式运行/结果；`E2E-DESTRIAL` Green；证据 `testing/evidence/wa-m0-2.md`）
- [x] **M0-3** 运营频道联动（正式运行发卡、方案/执行/核验；`E2E-DES*` 六条 Green；证据 `testing/evidence/wa-m0-3.md`）
- [x] **M0-4** 三入口工作台 + 事项页（`E2E-WABIND`；证据 `testing/evidence/wa-m0-4.md`）
- [x] **M0-5** Playwright 套件 + 双上下文 + `E2E-WACHANNEL`（证据 `testing/evidence/wa-m0-5.md`）
- [x] **M0-6** 全量回归与 H1～H4 准出（注册表 `mom/WA_MOCK_REGISTRY.md`；证据 `testing/evidence/wa-m0-6.md`；#175）
- [x] **M0** 完整前端 + 协议/实验 Mock（实验入口 + 运营频道 + 三入口；DES-UI 在 Mock 通过；H1～H4 准出）
- [x] **M1-0** 冻结远程 DES 读用例与任务卡（[mom/WA_M1_TASKS.md](mom/WA_M1_TASKS.md)；#176）
- [x] **M1-1** 正式 CASES + Red/Green（`E2E-WADES`/`WAREAD`/`WAOBS`、`RT-WADES-*`；#178/#180）
- [x] **M1-2** 正式投递水位（#181）
- [x] **M1-3** 实验控制与运营频道投影（#183）
- [x] **M1-4** 远程 DES E2E + M0 回归（#184）
- [x] **M1-5** 证据 / WAM 读路径 / 准出检查（证据 `testing/evidence/wa-m1-5.md`；#185）
- [x] **M1** 远程 DES 读取与正式投递（服务层 `/api/world/des`；T-50 `with_des` 见 `wa-des-connector.md` / #187；写路径仍 Mock）
- [x] **M2-0** 冻结远程 DES 写用例与任务卡（[mom/WA_M2_TASKS.md](mom/WA_M2_TASKS.md)；证据 `testing/evidence/wa-m2-0.md`；#194）
- [x] **M2-1** 正式 CASES + Red 空壳（[mom/WA_M2_1_PLAN.md](mom/WA_M2_1_PLAN.md)；证据 `testing/evidence/wa-m2-1-red.md`；#196）
- [x] **M2-2** 写路径服务层 Green（RT-WADES-09～14；证据 `testing/evidence/wa-m2-2-green.md`；#199）
- [x] **M2-3** 恢复与幂等加深（RT-WADES-15～17；[mom/WA_M2_3_PLAN.md](mom/WA_M2_3_PLAN.md)；证据 `testing/evidence/wa-m2-3-recovery.md`；#200）
- [x] **M2-4** DES 闭环与 RT-DES/DESC 回归（RT-WADES-18～19；[mom/WA_M2_4_PLAN.md](mom/WA_M2_4_PLAN.md)；证据 `testing/evidence/wa-m2-4-closed-loop.md`；#202）
- [x] **M2-5** 浏览器远程写 + M0/M1 回归（E2E-WAEXEC/WARECV/WADYN/WALOOP；[mom/WA_M2_5_PLAN.md](mom/WA_M2_5_PLAN.md)；证据 `testing/evidence/wa-m2-5-browser.md`；#206）
- [x] **M2-6** 证据 / WAM-04～06 / 准出检查（[mom/WA_M2_6_PLAN.md](mom/WA_M2_6_PLAN.md)；证据 `testing/evidence/wa-m2-6.md`；#207）
- [x] **M2** 远程 DES 动作与确认；双角色同一正式运行闭环（WA-03/04/05/08；服务层 `/api/world/des`；套件 `wa-m2-suite`）
- [x] **M3-0** 冻结生产只读用例与任务卡（[mom/WA_M3_TASKS.md](mom/WA_M3_TASKS.md)；证据 `testing/evidence/wa-m3-0.md`；#209）
- [x] **M3-1** 正式 CASES + Red 空壳；生产读合同方案（[mom/WA_M3_1_PLAN.md](mom/WA_M3_1_PLAN.md)；证据 `testing/evidence/wa-m3-1-red.md`；#213）
- [x] **M3-2** Bind / Observe / 水位服务层 Green（桩数据，`RT-WAPROD-01`/`02`；证据 `testing/evidence/wa-m3-2-green.md`；#218）
- [x] **M3-3** 权限 / 续读 / 延迟 / 写关闭（桩数据，`RT-WAPROD-03`～`06`；证据 `testing/evidence/wa-m3-3-green.md`；#220）
- [x] **M3-4** 浏览器生产读 + M0～M2 回归（桩数据，`E2E-WAPROD*`；证据 `testing/evidence/wa-m3-4-browser.md`；#224）
- [x] **M3-5** 证据 / WAM-07 / 准出检查（[mom/WA_M3_5_PLAN.md](mom/WA_M3_5_PLAN.md)；证据 `testing/evidence/wa-m3-5.md`；#228）
- [x] **M3** 生产只读 · 桩数据准出（写仍 Mock/DES；`wa-m3-5.md`；真站点只读另验）
- [x] **M4-0** 方案与准入清单（[mom/WA_M4_TASKS.md](mom/WA_M4_TASKS.md)；证据 `testing/evidence/wa-m4-0.md`；#230）
- [ ] **M4** 首个可查证生产写动作（维修工单；**准入齐后**才开写实现；见 `WA_M4_TASKS` §1）

入口拆分设计：[mom/DES_EXPERIMENT_OPS_SPLIT.md](mom/DES_EXPERIMENT_OPS_SPLIT.md)。产品壳与通用前门见 [ai-desktop/PLAN.md](ai-desktop/PLAN.md)（与 WA 切片并行，硬约束一致）。

---

## 业务内省（INT）

本节记录第 5 线已经开展的内省工作；分层记忆、会话上下文与后续联动见[第 5 线计划](features/conversation-memory/PLAN.md)。

> 授权：2026-11-18 用户批准 `docs/memory/INTROSPECTION_PLAN.md`（决策第 55 条）。验收用例见 `docs/memory/ACCEPTANCE.md`（业务内省部分已冻结）。
> **可执行说明书（弱 agent 入口）**：`docs/memory/INTROSPECTION_PLAYBOOK.md`；目录说明见 `docs/memory/README.md`。
> 每步流程：先写该步测试取得 Red → 并入 `CASES.md`、同步 `features.json` → 写实现到 Green；每步完成后更新本节与 Playbook 进度表，用户确认后再进入下一步。
> 默认关闭：`[introspection] enabled = false`；数据库只新建表，不改已有表。一步一个 PR。

- [x] **S0 冻结验收与进度清单**（2026-11-18）：业务内省用例冻结；补齐 RT-INT-13/14/15；RT-INT-01、04、05 暂缓，11、12 取消，02 待 S8；浏览器用例改名 `E2E-INTRO*`；RT-INT-03 改成与 MOM 真实字段一致
- [x] **S1 新表与 `Store` 读写方法**（`store.rs`，高风险，已批准）：存储层单元测试（`store.rs` 内，覆盖 RT-INT-09/26/27 的存储部分；RT 用例随 S4/S5 并入 `CASES.md`）（2026-11-19：11 个 `int_store_*` 单元测试先 Red（10 个业务断言失败）后 Green；新增 5 张表，不改已有表；水位只随 done 任务推进；租约、幂等、未读、主窗口会话唯一均在存储层事务内保证；主窗口会话的“不能删除”随 S5 实现）
- [x] **S2 `SourceAdapter` + `MomSource` + 方案采纳模式统计 + 校验器**（`introspect/`）：RT-INT-03、06、07、08（2026-11-19：`rt_int_03/06/07/08` 先 Red（空桩返回 0 条）后 Green；状态约定 ACCEPTED/FAILED；MomSource 只读，events limit≤1000）
- [x] **S3 发送闸门**：RT-INT-16、17、18、19、20、22（2026-11-19：`rt_int_16`～`22` 先 Red 后 Green；规则分主、模型 ±1 不能单独越阈；日上限原因含「另有 N 项」）
- [x] **S4 定时调度、租约、超时、取消、清理**：RT-INT-09、13、14、23（2026-11-19：`run_once` + `[introspection]` 默认关；先 Red 后 Green）
- [x] **S5 主窗口会话、推送、未读、权限、`ChatCard::Introspection`、`context_text` 标记**：RT-INT-21、24、25、26、27、28、29（2026-11-19：`push_finding` 写入唯一主窗口 + Introspection 卡 + 前缀；`is_operator` 恒 true、测试可注入拒绝；未读只计推送；`context_text` 保证前缀；记忆断言 G-9 跳过）
- [x] **S6 HTTP 与前端（角标、内省页、标注）**：E2E-INTROVIEW/LABEL/PUSH/UNREAD；RT-INT-10（2026-11-20：`/api/introspection/*`；会话列表主窗口角标；内省页否决/标注；fixture 驱动手动 run）
- [x] **S7 DES“植入真值”评测；模型解释层（默认关闭）**：RT-INT-15（2026-11-20：`model_explain` 默认 false；无槽位跳过并 `job_skipped`；`docs/memory/eval.md` + `coverage_against_truth`）
- [x] **S8 同设备/同批次描述性共现（第一阶段）**：RT-INT-02（2026-11-20：路径 B；结论标非根因；RT-INT-02b 根因复发留第二阶段）

已知缺口：G-1（误报标注）、G-3（闸门数字未校准）、G-4（无登录与角色）、G-6（无“个人”页签）、G-7（无推送数据）、G-8（无经验库）、G-9（无个人记忆模块）、G-10（无 regressed 与根因字段）。详见 `docs/memory/ACCEPTANCE.md`。

### 运营桌面与运营频道进度（D0–D3，设计见 mom/OPS_DESK.md）

- [x] **D0a 后端**（2026-11-19）：事件分级、运营频道发布器、`[mom]` 配置、`Store::ensure_conversation`、`ChatCard::OpsCase/OpsSummary`；RT-OPSDESK-01～05、08 转绿。尚未接入服务进程，开关默认关闭。
- [x] **D0b 服务与前端**（2026-11-19）：服务端按开关启动发布器并挂未读接口 `/api/mom/desk/unread`、`/read`；会话列表出现运营频道，渲染案例卡与汇总卡，未读角标；RT-OPSDESK-09、E2E-OPSCHANNEL、OPSOFF 转绿；E2E-OPSNOISE 的频道部分通过，桌面部分等 D1。证据见 `testing/evidence/ops-desk-d0b.md`。
- [x] **D1-1 运行时读模型**（2026-11-19）：`desk_view` + `OpsPublisher::open_case`；RT-OPSDESK-06、07 转绿。证据见 `testing/evidence/ops-desk-d1-1-red.md`。
- [x] **D1-2 服务端接口**（2026-11-19）：`GET /api/mom/desk`、`GET /api/mom/desk/cases/{id}`、`POST …/open-in-channel`；RT-OPSDESK-10 转绿。证据见 `testing/evidence/ops-desk-d1-2-red.md`。
- [x] **D1-3 前端桌面**（2026-11-19）：运营桌面页签、看板、筛选、详情抽屉；E2E-OPSDESK、OPSDRAWER、OPSNOISE、OPSCHANNEL、OPSOFF 全绿。证据见 `testing/evidence/ops-desk-d1-3.md`。
- [x] **D2 卡片批准**（2026-11-20）：决定 60；`OpsCase` 携带 scope/plan_revision；`POST …/approve`；E2E-OPSAPPROVE、RT-OPSDESK-11 转绿。证据见 `testing/evidence/ops-desk-d2.md`。
- [ ] **D3 任务/资源入口**：已确认并入 World Adapter M0（DES-31）；挂入 AI Desktop 运营区；见 [mom/WA_M0_TASKS.md](mom/WA_M0_TASKS.md)。
