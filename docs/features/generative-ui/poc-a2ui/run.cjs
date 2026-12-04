const { chromium } = require('playwright');
const http = require('http'), fs = require('fs'), path = require('path'), zlib = require('zlib');
const root = path.join(__dirname, 'dist');
const srv = http.createServer((q, r) => {
  let f = path.join(root, q.url === '/' ? 'index.html' : q.url.split('?')[0]);
  if (!fs.existsSync(f)) { r.statusCode = 404; return r.end(); }
  r.setHeader('content-type', f.endsWith('.js') ? 'text/javascript' : 'text/html'); r.end(fs.readFileSync(f));
}).listen(18921, async () => {
  const b = await chromium.launch(); const pg = await b.newPage();
  const external = [], js = [], errs = [];
  await pg.route('**/*', rt => { const u = rt.request().url(); if (u.startsWith('http://127.0.0.1')) { rt.continue(); } else { external.push(u); rt.abort(); } });
  pg.on('response', async r => { const u = r.url(); if (u.endsWith('.js')) { const body = fs.readFileSync(path.join(root, new URL(u).pathname)); js.push([path.basename(u), body.length, zlib.gzipSync(body).length]); } });
  pg.on('pageerror', e => errs.push(String(e))); pg.on('console', m => { if (m.type() === 'error') errs.push(m.text()); });
  await pg.goto('http://127.0.0.1:18921/'); await pg.waitForSelector('[data-testid=vega] svg', { timeout: 15000 });
  const out = {};
  out.good = { text: await pg.locator('[data-testid=card-good] [data-testid=a2-text]').innerText().catch(() => null), metric: await pg.locator('[data-testid=card-good] [data-testid=a2-metric]').innerText().catch(() => null), tableRows: await pg.locator('[data-testid=card-good] [data-testid=a2-table] tr').count(), bars: await pg.locator('[data-testid=vega] svg path[role=graphics-symbol]').count() };
  // 选中事件：点第一根柱子
  const bar = pg.locator('[data-testid=vega] svg path[role=graphics-symbol]').first(); await bar.click({ force: true }); await pg.waitForTimeout(300);
  out.selected = await pg.evaluate(() => JSON.stringify(window.__selected));
  out.unknown = { fallback: await pg.locator('[data-testid=card-unknown] [data-testid=fallback]').count(), rendered: (await pg.locator('[data-testid=card-unknown]').innerText()).slice(0, 120), errs: await pg.locator('[data-testid=card-unknown] [data-testid=errs]').innerText().catch(() => null) };
  out.newer = { fallback: await pg.locator('[data-testid=card-newer] [data-testid=fallback]').count(), errs: await pg.locator('[data-testid=card-newer] [data-testid=errs]').innerText().catch(() => null) };
  out.external = external; out.js = js; out.jsTotal = [js.reduce((a, x) => a + x[1], 0), js.reduce((a, x) => a + x[2], 0)]; out.pageErrors = errs;
  await pg.screenshot({ path: 'a2ui.png', fullPage: true });
  console.log(JSON.stringify(out, null, 1)); await b.close(); srv.close();
});
