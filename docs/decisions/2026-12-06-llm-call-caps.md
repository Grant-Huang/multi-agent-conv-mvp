# LLM 调用封顶：决策类输出 token 上限 768、前台生成总时长 150 秒

| 项目 | 内容 |
|---|---|
| 日期 | 2026-12-06 |
| 来源 | 派单 #735（第 2 线对 #727 ② soak 超时的裁决：服务端行为符合设计但暴露「慢速吐 token 写满 max_tokens」的产品缺口；单内已定三件事的做法，实现取值与机制归第 4 线）；用户 2026-12-06 批准本线在 `queued` 未放行时先行开工（见 #735 认领留言） |
| 状态 | 生效（RT-LLMCAP-01/02 Red→Green，#735） |
| 影响范围 | `crates/llm`（`Timeouts.generation`、`stream_once` 生成封顶、`chat_json` 决策类 max_tokens、`LlmConfig` 两个字段）；`docs/DESIGN.md` 配置表；7 个既有测试/示例的 `LlmConfig` 字面量补新字段（值 None，行为不变） |
| 相关设计 | [DESIGN.md](../DESIGN.md) 第 9 节（调用策略）、配置表；#727 ②、#735；soak 证据 [local-soak-2026-12-04](../testing/evidence/local-soak-2026-12-04.md) |

**一句话结论**：决策类结构化调用（turn_decision / route_decision / view_choice）单独设输出上限 `decision_max_tokens`（默认 768 token，配置可覆盖，`chat_json` 集中生效——调用点不会漏）；前台（Interactive）调用加生成总时长封顶 `generation_timeout_secs`（默认 150 秒、从第一个 token 起算、后台不限），超时走既有 E_LLM_TIMEOUT（TimeoutTotal），不新增错误码。

## 取值依据

- **768**：turn_decision / route_decision / view_choice 的 schema 字段全部有界（枚举 + 定长字符串，reason ≤ 40 字符），正常输出实测几十～几百 token，JSON 语法开销约 2 倍，768 ≈ 3 倍余量；soak 里写满 4096 的 6 次全部是空转（204–301 秒）。被上限截断的输出会走既有「格式不合格重试 / 最终失败」路径，不会产出半截决策。
- **150 秒**：soak 1054 次调用中 >60 秒的仅 16 次、>160 秒的 12 次且 11 次为 truncated 空转——正常前台调用远低于 60 秒；150 秒在 soak 客户端预算（180 秒）之内，慢机长回答也基本放行，空转则被拦下。

## 重复输出检测（单内第 3 项）：评估结论 = 不实现

- soak 证据里 11 次空转输出是「格式漫游」（如把提示词复述后反复补字），不是同一片段死循环，检测规则抓不到；
- llama.cpp 服务端已有 repetition penalty 可调，属推理服务侧参数；
- 客户端片段重复检测会误伤合法重复（JSON 数组、表格行、列表），且生成上限 + max_tokens 已把最坏损害封顶；
- 结论：本次不实现；若下次 soak 出现「同片段循环」的日志证据再立项。

## 与既有保护的分工

| 保护 | 拦什么 |
|---|---|
| 首 token 45s / total | 首字节前的排队与预填充 |
| idle 45s | 生成中完全停顿 |
| **generation 150s（新）** | 慢速出字不停（此前唯一拦不住的形态） |
| **decision_max_tokens 768（新）** | 决策类输出长度失控本身 |
| 熔断器 | 连续失败后的快速失败 |

## 变更记录

- 2026-12-06：首版（RT-LLMCAP-01/02 Red→Green；#735）。
