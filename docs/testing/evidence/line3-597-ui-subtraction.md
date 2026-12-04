# #597 界面减法（第 3 线部分 U-13～U-18）实施证据（2026-12-04）

依据：#597（界面减法审查，U-01～U-23 用户 2026-12-04 全部采纳）；宪章 CH-U5/CH-U4；决定 2026-12-04-agentone-single-user（单人化）、2026-12-04-prototype-review-outcomes（D-02/D-07）。

## 逐条落地

| 条目 | 改动 | 证据 |
|---|---|---|
| U-13 工作台内部名词 | `MOM 工作台`→`运营工作台`；`选择世界`→`工厂 / 数据来源`；删除 `world_id=…` 展示（工具栏「当前世界标识」行与事项详情两处）；看板/详情资源缺口单字→白话（`gapLabel()`：机→设备、料→物料、测→检测、人→人员、法→方法、环→环境）；来源徽标 `DES`→`仿真`（aria 改「来源类型」避免与新下拉撞名）；世界名 `· DES`→`· 仿真`；种子数据里 `DES 刀具磨损演练事项`→`刀具磨损演练事项`、摘要去 `case_id / world_id` 字样 | E2E-WABIND 全链断言（标题/标签/缺口白话/世界值） |
| U-14 仿真实验 | 标题去 `DES`；工厂/场景改下拉（演示工厂 / 刀具磨损，值保持后端标识）；种子移入 `<details>高级` 默认收起 | E2E-DESSTART/DESTRIAL/DESOPS（默认值路径不变） |
| U-16 案例卡 | 约束从卡片摘要解析后直接显示（`constraintText` 转白话），无约束不再输出「约束见下方」；紧急程度 `P0～P3`→`紧急/重要/一般/低`（`levelLabel()`） | E2E-OPSAPPROVE/OPSAUTOEXEC/OPSEXPIRE 卡面断言（批准链路不回退） |
| U-17 看板人名 | 种子数据 `调度 · 张明`→`调度`、`质量 · 李华`→`质量` | E2E-WABIND 详情「负责人调度」 |
| U-18 案例卡责任行 | 删除「责任：…」行（保留「批准人：…」） | E2E-OPSAPPROVE（批准后 supervisor 仍可见） |

U-06（入口合并）：**方案已发 #597 评论（推荐 A：三并二、看板并入频道视图），按验收标准第 4 条等用户批准后单独实现**，本 PR 不含。

## Red→Green

- Red（master 产品 + 本分支最终断言，`convm-wt-597red`）：mom-workbench / wa-des-remote / wa-prod-read 三套件 **8 failed**（运营工作台标题、工厂 / 数据来源标签、来源类型徽标、资源缺口白话、世界值断言等全部打在旧界面上）。
- 初轮 Red（首轮断言，六套件）：10 failed / 9 passed。
- Green（本分支）：七套件 mom-workbench / des-experiment / wa-des-remote / wa-des-write / wa-integration / wa-prod-read / **ops（批准链路回归）** = **30 passed (59.8s)**，0 failed。

## 自检

- `npm run typecheck` ✓；`npm test` 15 files / **53 passed** ✓；`npm run test:map` ✓（34 features）；`npm run build` ✓。
- `cargo fmt --check` ✓、`cargo clippy --all-targets -D warnings` ✓（零 Rust 改动；workspace 测试按 web-only 先例由 CI rust 作业 skip 覆盖，master 基线全绿见 PR #584/#585 的同一基线运行）。
- 验收标准 2 排查：`grep -rn "MOM\|DES" web/src` 可见文本仅剩代码标识与 aria/注释外已全部改白话；`world_id=`、单字标签、具体人名、「约束见下方」均不再渲染。

## 断言收敛说明

首轮 Green 中暴露三处断言自身问题并修正（属测试侧收敛，不涉产品行为）：
1. 新下拉 aria-label「工厂 / 数据来源」与来源徽标「数据来源」子串撞名（strict mode 命中 2 元素）→ 徽标 aria 改「来源类型」。
2. `case_id=` 前缀已改「案例 」，断言改文本值。
3. 世界标识展示删除后，spec 改断世界选择控件的选中值（程序状态）而非渲染文本。
