const { chromium } = require('playwright'); const fs = require('fs'), zlib = require('zlib');
(async () => {
  const b = await chromium.launch();
  for (const p of ['gptvis', 'vega', 'vega2']) {
    const page = await b.newPage(); const js = new Set();
    page.on('request', r => { const u = r.url(); if (u.endsWith('.js')) js.add(u.replace('http://127.0.0.1:18911/', '')); });
    await page.goto(`http://127.0.0.1:18911/${p}.html`); await page.waitForTimeout(1500);
    let raw = 0, gz = 0; for (const f of js) { const buf = fs.readFileSync('dist/' + f); raw += buf.length; gz += zlib.gzipSync(buf).length; }
    console.log(p, 'JS文件', js.size, '原始', (raw / 1024).toFixed(0) + ' KB', 'gzip', (gz / 1024).toFixed(0) + ' KB');
    await page.close();
  }
  await b.close();
})();
