const { chromium } = require('playwright');
(async () => {
  const browser = await chromium.launch();
  for (const eng of ['gptvis', 'vega']) {
    const ctx = await browser.newContext({ viewport: { width: 700, height: 700 } });
    const page = await ctx.newPage();
    const external = [], local = [], errors = [];
    // 断网：只放行 127.0.0.1，其余请求一律拦截并记录
    await ctx.route('**/*', route => {
      const u = route.request().url();
      if (u.startsWith('http://127.0.0.1:18911/') || u.startsWith('data:') || u.startsWith('blob:')) { local.push(u); return route.continue(); }
      external.push(u); return route.abort();
    });
    page.on('pageerror', e => errors.push(String(e).slice(0, 200)));
    page.on('console', m => { if (m.type() === 'error') errors.push(m.text().slice(0, 200)); });
    await page.goto(`http://127.0.0.1:18911/${eng}.html`);
    await page.waitForFunction(() => window.__renders >= 1, null, { timeout: 15000 });
    await page.waitForTimeout(800);
    // 渲染校验：数非空白像素 / 图形元素
    const probe = () => page.evaluate(async () => {
      const el = document.getElementById('chart');
      const svgMarks = el.querySelectorAll('svg path, svg rect').length;
      let painted = 0;
      for (const c of el.querySelectorAll('canvas')) {
        const ctx2 = c.getContext('2d'); if (!ctx2) continue;
        const d = ctx2.getImageData(0, 0, c.width, c.height).data;
        for (let i = 0; i < d.length; i += 4) if (!(d[i] > 245 && d[i+1] > 245 && d[i+2] > 245)) painted++;
      }
      return { canvases: el.querySelectorAll('canvas').length, svgMarks, painted, renders: window.__renders };
    });
    const res = { engine: eng, first: await probe() };
    // 本地切换：指标、图形类型（不调用模型：页面里本来就没有任何模型调用，只统计请求数）
    const before = local.length + external.length;
    await page.selectOption('#metric', 'output'); await page.waitForTimeout(600);
    res.afterMetric = await probe();
    await page.selectOption('#ctype', 'line'); await page.waitForTimeout(600);
    res.afterType = await probe();
    // 选中事件：点击图中央偏左的图形
    const box = await page.locator('#chart').boundingBox();
    await page.selectOption('#ctype', 'column'); await page.waitForTimeout(600);
    for (const fx of [0.22, 0.5, 0.78]) { await page.mouse.click(box.x + box.width * fx, box.y + box.height * 0.75); await page.waitForTimeout(150); }
    res.selected = await page.evaluate(() => window.__selected);
    // 表格替代
    await page.click('#tbl'); await page.waitForTimeout(200);
    res.tableRows = await page.locator('[data-testid=alt-table] tbody tr').count();
    res.newRequestsDuringSwitch = local.length + external.length - before;
    res.external = external; res.errors = errors.slice(0, 3);
    console.log(JSON.stringify(res));
    await page.click('#tbl'); await page.screenshot({ path: `${eng}.png` });
    await ctx.close();
  }
  await browser.close();
})();
