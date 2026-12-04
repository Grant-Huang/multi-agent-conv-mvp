# MOM-MCP 接入 AgentOne 的分工、调用链与阶段顺序（D-53～D-58）

| 项目 | 内容 |
|---|---|
| 日期 | 2026-12-04 |
| 来源 | 用户确认（2026-12-04：MOM-MCP 会话提交 #677 请宪章与设计线牵头对齐；审查会话提出 D-53～D-58，用户回复“D-53～D-58 按建议”；同日用户说明“要是有消息给他，可以发 issue 给 7 线”） |
| 状态 | 有效 |
| 影响范围 | World Adapter、DES、生产世界接入；`docs/INTEGRATION_PLAN.md` 研发线表（新增第 7 线）；`docs/DESIGN.md` 第 0.3 节；MOM-MCP 仓库文档 |
| 相关设计 | [mom/MOM_MCP_ALIGNMENT.md](../mom/MOM_MCP_ALIGNMENT.md)（本决定的落地设计）；[mom/WORLD_ADAPTER.md](../mom/WORLD_ADAPTER.md) 第 1、3 节；[mom/WA_M3_ODOO_PILOT_REVIEW.md](../mom/WA_M3_ODOO_PILOT_REVIEW.md) |

**一句话结论**：MOM-MCP 作为第 7 线接入。它的 Mock MES 是“模拟的源系统”，与真实 MES 一样只经 World Adapter 读写，写入必须先在案例卡批准。DES 以 MOM-MCP 的 `mom-des` 为演进方向，本仓 DES 冻结为回归基线。对 AgentOne 公开的世界契约以本仓为准，连接器与本体以 MOM-MCP 为准。阶段顺序是先 Odoo 首站只读，再 OpenMES、Carbon，写入最后另评。

## 背景

- **MOM-MCP** 是项目方的另一个仓库（[Grant-Huang/MOM-MCP](https://github.com/Grant-Huang/MOM-MCP)），全 Rust。它有两条交付线：
  - 一是 Mock MES 加 DES，提供工单、库存、质量、谱系等业务工具和五个行业场景；
  - 二是外部系统只读适配，连接 Odoo、OpenMES、Carbon 三个源系统。
- 本仓已按 Git SHA 依赖它的 `mom-external-adapter`，见 [WA_M3_LIVE_OBSERVE_PLAN.md](../mom/WA_M3_LIVE_OBSERVE_PLAN.md)。
- 2026-12-04，宪章 v1.7 把产品改名为 AgentOne，只做单人应用。同日 MOM-MCP 会话开了 [#677](https://github.com/Grant-Huang/multi-agent-conv-mvp/issues/677)，请独立于第 1～6 线和第 10 线的宪章与设计线牵头对齐两仓设计。
- 术语：
  - 本仓的 **MOM** 指案例、方案、审批与动作记录的权威，见宪章 CH-P6。
  - **World Adapter** 是访问仿真或真实工厂的统一接口层。
  - **DES** 是离散事件仿真工厂。

## 问题

两仓文档在下列几处冲突。不对齐会出现：Agent 绕过审批直接写业务数据；两套 DES 各自加功能；同一份接口契约在两仓漂移。逐项对照见 [MOM_MCP_ALIGNMENT.md](../mom/MOM_MCP_ALIGNMENT.md) 第 1 节 MX-01～MX-10。

## 决策依据

1. 用户 2026-12-04 回复“D-53～D-58 按建议”，以及“发 issue 给 7 线”。
2. 宪章 v1.7（本仓 `64ecb9a1`）的相关条款：
   - 第 3 节第 2 条：“读写仿真或真实工厂只经 World Adapter”，“批准只在运营频道的案例卡上做”；
   - 第 3 节第 1 条：只有一个产品主轴；
   - CH-P6：业务事实归源系统；
   - CH-P8：生产模式不静默回退到模拟；
   - CH-G4：外部系统只经标准连接器。
3. MOM-MCP `12d445e` 的 `docs/DESIGN.md`：
   - 「MCP 与运行实例」写明可代理写动作的 `call_tool` 需配置为 `workspace_write`，即 Agent 可直接写；
   - 「扩展与发布」写明“保留 AgentNexus 旧 CNC 调用的兼容入口，以同一基线做轨迹对比”；
   - 「P2 运行边界」写明 `mom-des` 在 SQLite 事务内保存 run 状态；
   - README 列出 CNC、SMT、按单装配、钣金、线束五个行业。
4. 本仓 [WORLD_ADAPTER.md](../mom/WORLD_ADAPTER.md) 第 2 节写明：本仓 `crates/des` 的 `Sim` 状态在内存中，MCP 子进程重启后旧世界不可用。推断：在持久化与多行业上，`mom-des` 更适合作为演进方向。
5. 契约重复：同一 M3 Observe 契约同时写在 MOM-MCP [EXTERNAL_ADAPTER_DESIGN](https://github.com/Grant-Huang/MOM-MCP/blob/12d445e6e492447da107fb10986aecc71c2cfc1a/docs/EXTERNAL_ADAPTER_DESIGN.md)「M3 Observe 联审契约」（候选 v1）和本仓 WORLD_ADAPTER 第 3 节。DEV_STANDARD 第 3.1 节要求一件事只在一处描述。
6. Odoo 首站审批单状态仍为“待批准”，正式来源 0/3（[WA_M3_ODOO_PILOT_REVIEW.md](../mom/WA_M3_ODOO_PILOT_REVIEW.md)；MOM-MCP ADAPTER_READ）。

## 定了什么

| 编号 | 决定 |
|---|---|
| D-53 | **DES 演进方向是 MOM-MCP 的 `mom-des`。** 本仓 `crates/des`、`an-des-mcp` 冻结为 M2 回归基线：只修缺陷，不加新能力。是否退役另行评审，前提是 `mom-des` 经 World Adapter 接入，并通过同一套 M2 归一化轨迹对比 |
| D-54 | **Agent 访问 Mock MES 只经 World Adapter。** 读走 Observe；写走“方案 → 案例卡批准 → 可信服务 Execute”，回执写回 MOM 动作记录。直接把业务 MCP 挂给 Agent 只用于测试与评测配置，正式配置不暴露写工具。Mock MES 在本仓的定位是“模拟的源系统”，不是 MOM |
| D-55 | **契约一处权威。** 对 AgentOne 公开的世界契约（绑定、能力含 `access_mode`、Observe / Execute 数据结构、公开错误码）以本仓 WORLD_ADAPTER 为准；连接器内部、源字段映射、工单本体、Mock MES 工具与 DES 模型包以 MOM-MCP 为准；对方一律引用。`mom-external-adapter` 按业务系统连接器对待，连接器契约获批后按其补齐 |
| D-56 | **MOM-MCP 浏览器验收台是开发测试工具**，不进 AgentOne 产品导航 |
| D-57 | **阶段顺序**：S0 文档对齐 → S1 模拟路径经 World Adapter 串联 → S2 DES 轨迹对比 → S3 Odoo 首站只读 → S4 OpenMES、Carbon 逐站 → S5 写入按 M4 另评。S1、S2 可与 S3 并行。Odoo 首站审批单涉及部署、凭据与出站，由项目方单独批准，**不随本决定生效** |
| D-58 | **新增第 7 线**（MOM-MCP 会话）：负责 Mock MES、DES 内核与模型包、外部连接器的实现，代码在 MOM-MCP 仓库。派给第 7 线的 Issue 开在本仓，标签 `dispatch` + `line:7`。第 3 线继续负责本仓 World Adapter 宿主侧 |

## 简单设计

见 [MOM_MCP_ALIGNMENT.md](../mom/MOM_MCP_ALIGNMENT.md)：

- 第 2 节：两仓职责表。
- 第 3 节：权威落点表。
- 第 4 节：模拟运行与正式只读两条调用链，以及两链共用的 5 条契约用例，覆盖 401、403、503、502 和模式标识。
- 第 5 节：S0～S5 的准出证据与回滚边界。
- 第 6 节：拆单计划。

## 没选什么

| 做法 | 为什么没选 |
|---|---|
| D-53·B 两套 DES 长期并存 | 两边会各自加功能，同一场景的结论无法对照 |
| D-53·C 本仓 DES 为主，MOM-MCP 只做 Mock MES | 本仓 DES 无跨重启持久化，只有 CNC；MOM-MCP 已有五行业模型包 |
| D-54·B 仿真世界允许 Agent 直接写 | 违反宪章第 3 节第 2 条“读写仿真或真实工厂只经 World Adapter”，且模拟与真实的写路径会不一致，到真实站点时要重做审批链 |
| 契约在两仓各写一份、定期同步 | 违反 DEV_STANDARD 第 3.1 节，漂移不可避免 |
| Issue 开在 MOM-MCP 仓库 | 本仓派工巡检、认领时限、每线上限都以本仓 Issue 为准；审查会话对 MOM-MCP 只有读权限 |

## 影响与后续

- 本 PR 的改动：
  - `docs/INTEGRATION_PLAN.md` 研发线表新增第 7 线；
  - `docs/DESIGN.md` 第 0.3 节新增一行；
  - `docs/GLOSSARY.md` 登记 MOM-MCP、Mock MES，研发线数量改为 8 条；
  - `docs/mom/WORLD_ADAPTER.md` 第 1 节加一句引用。
- 宪章与设计线按设计第 6 节开派工单，回链 #677。
- 第 3 线：`docs/mom/DES_CLOSED_LOOP.md` 等 DES 文档在下次改动时注明“冻结为回归基线（D-53）”。
- 项目方：单独批准 Odoo 首站审批单后，S3 才能开工。

## 出问题先看

- 正式配置下 Agent 工具列表里出现 Mock MES 写工具：违反 D-54。查 `config.toml` 的 MCP 配置和 World Adapter 绑定。
- 绑定来源失效却返回了数据：查返回结果的模式标识，以及设计第 4.3 节用例 3。
- 两仓契约字段不一致：以本仓 WORLD_ADAPTER 为准（D-55），在 MOM-MCP 开改引用的单。

## 变更记录

- 2026-12-04：新建。
