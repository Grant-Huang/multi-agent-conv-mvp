# G0：图表引擎 POC 结果（#603，决定 D-18）

| 项目 | 内容 |
|---|---|
| 日期 | 2026-12-04 |
| 状态 | 结果；用户 2026-12-04 已按推荐批准选 Vega-Lite（[决定](../../decisions/2026-12-04-generative-ui-g0-choices.md)） |
| 测试环境 | 容器内 Chromium（Playwright 自带）；候选版本 `@antv/gpt-vis` 1.4.1、`vega` 6.4.0 / `vega-lite` 6.5.0 / `vega-embed` 7.4.0 |
| 数据 | 原始方案第 10.1 节的 SMT 示例数据，**模拟数据**（3 条产线 × OEE / 产量 / FPY） |
| 源码 | [poc/](poc/README.md)（可复现，不进产品构建） |

## 结论

**推荐 Vega-Lite（用 `vega-lite` 编译 + `vega` 视图，不带 `vega-embed`）。** 理由（均有下面的实测）：

1. 两者都能断网渲染、许可证都可用；
2. Vega-Lite 页面实际加载的 JS 只有 GPT-Vis 的约 **三分之一**（gzip 269 KB 对 714 KB）；
3. Vega-Lite 有**公开的选中事件**，GPT-Vis 1.4.1 没有；
4. 渲染成 SVG，图形是页面里的真实元素，便于后续加无障碍描述和测试断言；GPT-Vis 渲染到 `<canvas>`，只能靠表格替代。

GPT-Vis 的长处（样式更现成、中文流式语法、28 种分析标注）本期用不上：D-17 规定模型只输出自有的 ViewSpec，由我们的代码映射成图表，引擎可换；D-24 把分析类组件排除在本期之外。

## 硬门槛

| 项 | GPT-Vis | Vega-Lite（vega-lite + vega） | 怎么测的 |
|---|---|---|---|
| 断网可渲染 | 通过：外部请求 0 | 通过：外部请求 0 | Playwright 只放行 `127.0.0.1`，其余请求一律拦截并记录；柱状、折线、切换后都画出了图（截图核对 + 非白像素数随图形变化），页面无报错 |
| 打包产物里写死的外部地址 | 无（只有 SVG/XHTML 命名空间与 `http://localhost/` 基址） | `vega-embed` 版本里有：`vega.github.io/schema` 两个（仅是规格里的标识，不会被请求）、`vega.github.io/editor`（“Open in Vega Editor”菜单，**关闭 actions 即不触发**）、一个 GitHub issue 链接（注释）；不用 `vega-embed` 的版本不含编辑器链接 | `grep -oE "https?://…"` 扫描 `dist/assets/*.js` |
| 许可证（含传递依赖） | 105 个包：MIT 77、ISC 22、BSD-3-Clause 3、0BSD 1、Apache-2.0 1、MIT AND ISC 1；**无 GPL/AGPL/LGPL/未知** | 87 个包：BSD-3-Clause 38、ISC 28、MIT 18、0BSD 2、Unlicense 1；**无 GPL/AGPL/LGPL/未知** | `lic.cjs` 按 `node_modules` 解析规则走依赖闭包，读各包 `package.json` 的 `license` |
| 安装包体积（页面实际加载的 JS） | 3 个文件，原始 **2,521 KB**，gzip **714 KB** | `vega-lite`+`vega`：3 个文件，原始 **786 KB**，gzip **269 KB**；若加 `vega-embed`：原始 844 KB，gzip 289 KB | `size.cjs`：Playwright 记录页面加载的 `.js`，读 `dist/` 里的文件算原始与 gzip |

对照：现有前端全部 JS 原始 566 KB、gzip 164 KB（`web/dist`，2026-12-04 master）。两个引擎都应**按需加载**（出现图表卡时才 `import()`），不进首屏。

## 交互项

| 项 | GPT-Vis | Vega-Lite | 说明 |
|---|---|---|---|
| 本地切换指标 | 通过 | 通过 | 重新渲染，期间新增请求 0（不调用模型） |
| 本地切换图形类型（柱↔折线） | 通过 | 通过 | 同上 |
| 选中事件 | **没有公开接口** | 通过：点击第三根柱子，`addSignalListener` 收到 `SMT-03` | GPT-Vis 1.4.1：`GPTVis` 配置无事件入口；包里只有类型声明 `WrapperConfig.onChartReady`，在 `dist/esm` 的 JS 里没有任何引用（`grep -rn onChartReady` 仅命中 `.d.ts`）。要拿到事件只能伸进底层 G2 的内部对象，升级就可能断 |
| 无障碍：表格替代 | 通过（页面自有表格，两者共用同一份实现） | 通过 | 「切换为表格」不依赖引擎；GPT-Vis 是 canvas，屏幕阅读器读不到图形本身，Vega 的 SVG 可以加 aria 描述 |

## 没有测的 / 需要你知道的

- **CSP（内容安全策略）**：Vega 在浏览器里编译表达式默认用 `Function`（需要 `unsafe-eval`）；若要在严格 CSP 下运行，需配合 `vega-interpreter`。本项目目前没有查到 CSP 配置（`grep -rni "content-security-policy" crates web/src` 无结果，**推断**：当前不受限），G1 实现时再确认，不在本 POC 范围。
- **GPT-Vis 的 G2 是否也用 `Function`**：没有测。
- **只测了 Chromium**，没测 Safari / Firefox。
- **性能**：只用了 3 个数据点，没测大数据量；REQ-generative-ui-01 规定少于 3 个数不画图，常见规模是几十个点，G1 再做压测。
- 没有使用 AntV chart-visualization Skill 的远程渲染（`antv-studio.alipay.com`），符合 D-18 的禁令。
