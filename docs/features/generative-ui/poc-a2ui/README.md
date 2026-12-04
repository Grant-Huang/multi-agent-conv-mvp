# A2UI 实测（#603，D-45）

对应结果见 [G0-engine-poc.md](../G0-engine-poc.md) 第“A2UI 实测”节。这里只是实测用的最小页面，不进产品代码。

复现（Node 22+，需要能访问 npm 注册表和 Playwright Chromium）：

```bash
cd docs/features/generative-ui/poc-a2ui
npm install
npx vite build
node run.cjs   # 断网加载 dist、点选柱子、检查降级，打印 JSON 结果
```

内容：自定义 A2UI 目录（Column / Text / Metric / Table / VegaChart），数据通过 `@path` 绑定数据模型；VegaChart 内部用 vega-lite 编译 + vega View，并按需 `import()`。`run.cjs` 把外部请求全部拦截并记录。
