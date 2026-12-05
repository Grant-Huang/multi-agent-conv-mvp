// #603 G1 PR ③：会话里的图表卡（契约 docs/contracts/view-spec.md；决定 2026-12-04-view-card-g1-design）。
// 卡片由测试夹具接口 /api/desktop/v1/view/fixture/seed 经真实的 build_view_card 生成（只在 test_fixtures=true 才有）。
import { test, expect, type Page } from '@playwright/test';

test.afterEach(async ({ page }, info) => { await page.screenshot({ path: info.outputPath('page.png'), fullPage: true }); });

/** 造一张卡并打开它所在的会话 */
async function seedAndOpen(page: Page, variant = 'ok', source = 'system') {
  const r = await page.request.post('/api/desktop/v1/view/fixture/seed', { data: { variant, source } });
  expect(r.ok()).toBeTruthy();
  await page.goto('/');
  await page.getByRole('button', { name: /图表卡验证/ }).first().click();
  return page.getByTestId('view-card');
}

test('E2E-VIEW-RENDER: 图表卡可见截至时间、口径与单位、来源强弱、真实/仿真/模拟标记', async ({ page }) => {
  const card = await seedAndOpen(page);
  await expect(card).toBeVisible();
  await expect(card).toContainText('各产线 OEE');
  await expect(card).toContainText('截至 2026-12-03');
  await expect(card).toContainText('近 7 天加权平均');
  await expect(card).toContainText('系统记录（精确关联）');
  await expect(card).toContainText('仿真数据');
  await expect(card.getByTestId('view-unit')).toContainText('单位：%');
  // 图是真的画出来了（svg 里有柱），不是占位
  await expect(card.getByTestId('view-vega').locator('svg')).toBeVisible();
  // 不显示英文值（V10）
  await expect(card).not.toContainText('system_exact');
  // 系统来源不带“尚无系统数据核验”
  await expect(card).not.toContainText('尚无系统数据核验');
});

test('E2E-VIEW-RENDER-DOC: 来源是文档时卡上写明尚无系统数据核验（V12）', async ({ page }) => {
  const card = await seedAndOpen(page, 'ok', 'document');
  await expect(card).toContainText('尚无系统数据核验');
  await expect(card).toContainText('文档');
});

test('E2E-VIEW-OFFLINE: 拦截外网后图表卡渲染正常，外部请求为 0', async ({ page, baseURL }) => {
  const external: string[] = [];
  await page.route('**/*', (route) => {
    const u = route.request().url();
    if (u.startsWith(baseURL!) || u.startsWith('data:') || u.startsWith('blob:')) return route.continue();
    external.push(u);
    return route.abort();
  });
  const card = await seedAndOpen(page);
  await expect(card.getByTestId('view-vega').locator('svg')).toBeVisible();
  expect(external).toEqual([]);
});

test('E2E-VIEW-LOCAL: 切换指标、柱/折线、表格都在本地完成，不发请求、不调模型', async ({ page }) => {
  const card = await seedAndOpen(page);
  await expect(card.getByTestId('view-vega').locator('svg')).toBeVisible();
  // 之后所有交互不得产生任何 /api 请求（包括发消息、调模型）
  const calls: string[] = [];
  page.on('request', (r) => { if (r.url().includes('/api/')) calls.push(`${r.method()} ${r.url()}`); });
  await card.getByRole('button', { name: '产量', exact: true }).click();
  await expect(card.getByTestId('view-unit')).toContainText('单位：件');
  await card.getByRole('button', { name: '折线', exact: true }).click();
  await expect(card.getByRole('button', { name: '折线', exact: true })).toHaveAttribute('aria-pressed', 'true');
  await card.getByRole('button', { name: '切换为表格', exact: true }).click();
  await expect(card.getByTestId('view-table')).toContainText('SMT-1');
  await expect(card.getByTestId('view-table')).toContainText('82.5');
  await card.getByRole('button', { name: '切换为图表', exact: true }).click();
  await expect(card.getByTestId('view-vega').locator('svg')).toBeVisible();
  expect(calls).toEqual([]);
});

/** 四种必须降级的情形各自验证；ID 以 E2E-VIEW-FALLBACK 起头，变体写在冒号后 */
async function expectFallback(page: Page, variant: string) {
  const card = await seedAndOpen(page, variant);
  const fb = card.getByTestId('view-fallback');
  await expect(fb).toBeVisible();
  await expect(fb).toContainText('这张图暂时无法显示，已改用表格');
  await expect(fb).toContainText('SMT-3');
  await expect(fb).toContainText('88.9');
  await expect(card.getByTestId('view-vega')).toHaveCount(0);
}

test('E2E-VIEW-FALLBACK: 目录外组件降级为表格加一句提示，数据仍在', async ({ page }) => expectFallback(page, 'unknown_component'));
test('E2E-VIEW-FALLBACK-PROTO: 协议版本更高降级', async ({ page }) => expectFallback(page, 'newer_protocol'));
test('E2E-VIEW-FALLBACK-SCHEMA: 契约版本更高降级', async ({ page }) => expectFallback(page, 'newer_schema'));
test('E2E-VIEW-FALLBACK-NOA2UI: 缺编译消息降级', async ({ page }) => expectFallback(page, 'no_a2ui'));
