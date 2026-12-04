# 图表引擎 POC 源码（G0，#603）

结论与数字见 [../G0-engine-poc.md](../G0-engine-poc.md)。这里只放可复现的最小源码，**不进产品构建**（不在 `web/` 里，不被任何 `package.json` 引用）。

复现步骤（在一个空目录里）：

```bash
# 1. 复制本目录文件，然后安装候选库
npm init -y && npm pkg set type=module
npm i react@18 react-dom@18 @antv/gpt-vis vega vega-lite vega-embed vite @vitejs/plugin-react
# 2. 打包（三个页面：gptvis / vega / vega2）
npx vite build
# 3. 起静态服务（端口 18911），然后用 Playwright 跑断网渲染、体积、许可证三项
python3 -m http.server 18911 -d dist &
node run.cjs      # 断网渲染、本地切换、选中事件、表格替代；外部请求列表
node size.cjs     # 每个页面实际加载的 JS：原始与 gzip 体积
node lic.cjs      # 依赖闭包的许可证统计
```

数据取自原始方案第 10.1 节，**模拟数据，仅用于 POC**（`data.js`）。
