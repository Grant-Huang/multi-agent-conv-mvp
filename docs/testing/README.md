# 测试指南

先读 [功能地图](../feature-map/README.md)、[覆盖与证据](../feature-map/COVERAGE.md)、[方案审查与设计](DESIGN.md)、[端到端用例](CASES.md)（一个用例一个文件，见 [CASE_REGISTRY.md](CASE_REGISTRY.md)），进度见 [计划](PLAN.md)。当前远端代码已与原快照不同，地图不把旧的未提交实现当作当前版本。

## 一次可重复的验证

需要 Rust/Cargo、Node 22+、npm，以及 Playwright 安装的 Chromium。云环境激活示例：

```bash
export CARGO_HOME=/workspace/.cargo RUSTUP_HOME=/workspace/.rustup
export PATH="/workspace/.cargo/bin:$PATH"
cd web
npm ci
npx playwright install chromium --with-deps
# 不要设置 PLAYWRIGHT_CHROMIUM_EXECUTABLE_PATH。
# 配置若发现 /usr/bin/chromium 会改用它，并发出警告；那不是基线。
npm run test:map
npm run verify
```

基线浏览器是上面这条命令装下来的 Playwright Chromium。发行版自带的 Chromium 不作为基线。2026-12-04 的云容器把 `PLAYWRIGHT_CHROMIUM_EXECUTABLE_PATH` 指到预装浏览器，master `9c62773f` 上有 7 条失败：E2E-DESOPS、E2E-DESPAUSE、E2E-DESLOOP、E2E-INTROVIEW、E2E-INTROLABEL、E2E-INTROPUSH、E2E-INTROUNREAD。这 7 条用例以及 `OpsCards.tsx`、`IntrospectionPanel.tsx`、`waMockServer.ts` 到 `3ef28bdf` 都没有改动，夜间在该提交上全绿，7 条都通过：<https://github.com/Grant-Huang/multi-agent-conv-mvp/actions/runs/47394410752>。所以这 7 条不是主干回归，不另派修复。E2E-TICKER 在同一次全套里通过；容器里整套偶发、单独重复又通过，基线环境没有复现，先不派单。

端口必须空闲：18787（默认服务）、18789（就绪检查）、18792（DES 实验与内省共用）。18792 被别的进程占用时，用例会连到那个进程上，表现为运营卡没有「批准（方案修订…）」按钮，或内省列表里没有 `.intro-item`。先查端口，不结束不属于这次的进程。

verify 顺序：地图检查→Vite/TS构建→Cargo build（CARGO_TARGET_DIR=target）→真实 Chromium 用例。占用专用 loopback 18787，不复用现有服务器。所有业务数据在一次性临时目录，状态记录在 web/test-results/runtime/state.json；证据先保留，不自动删除目录。

只执行已构建的浏览器测试可用 npm run test:e2e。无需真实模型密钥、搜索或 ACP 安装；外部模型是受控替身，应用/HTTP/SSE/SQLite/文件工具真实运行。

## 测试分类

测试分为静态检查、单元、集成与契约、仿真、浏览器 E2E、长程与真实环境、安全与依赖七类。各类在哪一层 CI 运行、耗时上限多少，以 [集成流水线](../fencing/INTEGRATION_PIPELINE.md) 第 5.1 节为准。放置约定：

- **单元测试**：Rust 写在 crate 的 `src/` 内（`#[cfg(test)]`），web 写在 `web/src/**/*.test.ts`。
- **集成与契约测试**：写在 `crates/<crate>/tests/`。
- **仿真测试**：文件名以 `mom_des` 或 `des_` 开头。
- **浏览器 E2E**：写在 `web/e2e/`。
- 单个用例预计超过本类上限（单元 5 秒、集成 30 秒、仿真与 E2E 60 秒）时，在用例注释里写明原因，并在 PR 正文说明。

## 证据与判定

web/test-results/results.json、junit.xml、cases 下截图/失败 trace，playwright-report 下 HTML。runtime 下保存后端日志、模型事件和临时数据位置。HTML 可用 npx playwright show-report 在本机查看；不为云 onboarding 制造 localhost 预览链接。

每次记录代码版本和 diff、Case/Feature ID、命令/退出码、passed/failed/skipped、证据路径和清理结果；没有运行就是未验证。模型被替换，所以通过不能解释为真实模型质量达标。

## 其他检查与开发顺序

仓库根执行 CARGO_TARGET_DIR=target cargo test --locked、cargo clippy --locked --all-targets、cargo fmt --all -- --check；web 内 npm test、npm run build。保留现有 CI 门禁，不修改它们，也不声称本地通过已等于远端 CI 通过。

新增/改变功能先在 `docs/testing/cases/` 写下用例并配上可执行测试，再改实现；测试定稿后不为迎合实现改断言或跳过。不同层级分别记录：浏览器 E2E、HTTP E2E、Runtime 集成、组件/单元、真实外部依赖。校验器测试会故意输入非法地图确认能失败。

方案实施与本次实测结果见 RESULTS.md；持续维护时重复 npm run test:map 和相关浏览器用例。

## 子进程HTTP服务就绪

预留端口后释放再启动子进程时，不能仅凭TCP连接成功判定就绪。测试须确认自身子进程的监听日志或可靠的服务身份，并检查子进程仍存活；独立捕获输出并保留失败诊断。`server/tests/support/service_readiness.rs`在同一测试二进制内只串行化端口预留至自身监听确认的交接窗口，后续业务请求仍并行；不以`--test-threads=1`或重试业务断言掩盖竞争。每次启动有期限，结束kill/wait自身子进程并清理临时目录。
