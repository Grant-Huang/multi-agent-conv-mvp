# #597 U-06 入口三并二（方案 A）实施证据（2026-12-04）

依据：#597 U-06；方案 A 由用户 2026-12-04 批准（"D-35 按 A"，见 issue 评论）。宪章 3.2（批准只在运营频道案例卡）；决定 2026-12-04-agentone-single-user、2026-12-04-prototype-review-outcomes（D-02/D-07）。

## 落地内容

- **左栏运营区 = 「运营频道」+「仿真实验」两个入口**：删除「运营桌面」「运营工作台」一级按钮（`ops-entry-desk`/`ops-entry-workbench` testid 不再存在）；「运营频道」按钮含未读徽标（原桌面按钮迁移），点击直达频道会话。
- **看板并入频道视图**：频道页头部「会话流 / 看板」切换（`role=tablist` aria-pressed）；看板视图整体复用 `MomWorkbench`（新增 `backLabel` prop，频道内为「返回会话流」；h1 改「运营看板」；世界选择/入口分页持久化不变）。
- **删除 `OpsDesk.tsx`**（桌面读模型页 + 六问抽屉，312 行）：`/api/mom/desk*` 接口与后端**零改动**（`opsDeskCase` 仍被案例卡「查看方案/核验证据」使用；列表接口保留在后端，仅前端不再消费）；汇总卡提示「见运营桌面」→「见运营频道」；频道内 DES 返回链接改「返回仿真实验」。
- **类型收敛**：`DesktopMainView` 移除 `desk`/`mom-workbench`（含 localStorage 恢复白名单）。

## 测试变更（删除 + 迁移 + 新增）

- **删除**：`E2E-OPSDESK`（桌面风险排序/折叠/筛选）、`E2E-OPSDRAWER`（六问抽屉）——两者覆盖的页面随方案 A 移除；其后端能力（`/api/mom/desk*`、RT-OPSDESK-01～14）不受影响。
- **迁移**：OPSAPPROVE/OPSAUTOEXEC/OPSEXPIRE/OPSNOISE/OPSPLAN/WABIND/DESOPS/DESPAUSE/DESLOOP/DESISO 的导航步骤改为左栏「运营频道」直达或频道页切看板；OPSNOISE 去掉桌面段（「不静默丢弃」由频道流全量断言承接）；OPSAPPROVE/OPSAUTOEXEC 去掉桌面同步段。
- **新增**：`E2E-OPSCHANNELVIEW`（单入口 + 视图切换 + 看板无批准按钮 D-02 + 返回会话流）；用例登记 `docs/testing/cases/E2E-OPSCHANNELVIEW.yaml`，删除两旧用例 YAML；`ops-desk.yaml` sources 移除 OpsDesk.tsx；experience-map UX-07 的 I1/I3 与 journeys.json 重指向（I1 改述新入口路径，I3 用例改 E2E-OPSCHANNEL）。

## Red→Green

- **Red**（origin/master 产品 + 本分支 spec，master 树构建）：三套件 **8 failed / 9 passed**——失败集中在 `ops-entry-channel` 不存在、「运营频道视图」tablist 不存在、「运营看板」标题不存在、旧导航链失效。
- **Green**（本分支）：三套件 **17 passed (54.2s)**，0 failed。

## 自检

- `npm run typecheck` ✓；`npm test` 20 files / **66 passed** ✓；`npm run test:map` ✓（34 features / 137 browser cases）；`npm run test:map` 含 experience map ✓；`npm run build` ✓。
- 批准链路（D-02）：OPSAPPROVE/OPSAUTOEXEC/OPSEXPIRE 全部仍在频道卡上完成批准，E2E-OPSCHANNELVIEW 额外断言看板视图无批准按钮。
- CH-U7 无页面级滚动：视图切换为页头按钮，无新增滚动容器。
