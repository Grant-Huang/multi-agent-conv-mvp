import { test, expect, type Page } from '@playwright/test';
import { prepareWaMockArtifacts, startWaMockServer, type WaMockHandle } from './helpers/waMockServer';

/**
 * #755 S1-f：运营桌面“演示时钟条”（docs/mom/OPS_DESK.md 第 3.3 节）。
 * 接口（WORLD_ADAPTER 4.6.3）由第 3 线 #749 提供，合并前用 page.route 模拟；
 * 字段口径待 #757 确认，集中在 web/src/desktop/demoClock.ts。
 */
test.afterEach(async ({ page }, info) => {
  await page.screenshot({ path: info.outputPath('page.png'), fullPage: true });
});

let server: WaMockHandle | undefined;
const base = () => {
  if (!server) throw new Error('mock server not started');
  return server.base;
};

test.beforeAll(async () => {
  test.setTimeout(300_000);
  prepareWaMockArtifacts();
});
test.beforeEach(async () => {
  server = await startWaMockServer(test.info().title.slice(0, 16).replace(/\W/g, ''));
});
test.afterEach(async () => {
  if (server) {
    await server.stop();
    server = undefined;
  }
});

/** 可变的假运行状态 + 记录收到的控制请求。 */
function fakeRun(over: Record<string, unknown> = {}) {
  const state: Record<string, unknown> = {
    world_id: 'w-demo',
    run_id: 'r-demo',
    profile: 'demo',
    provenance: 'simulated',
    phase: 'live',
    status: 'playing',
    ratio: 15,
    committed_minute: 2 * 1440 + 8 * 60 + 42,
    horizon_minute: 5 * 1440,
    stop_reason: null,
    last_error: null,
    expiring_approvals: [],
    pending_approvals: [],
    ...over,
  };
  const calls: { path: string; body: Record<string, unknown> }[] = [];
  return { state, calls };
}

async function mockRun(page: Page, run: ReturnType<typeof fakeRun>) {
  await page.route('**/api/world/des/run**', async (route) => {
    const url = new URL(route.request().url());
    if (route.request().method() === 'GET') {
      return route.fulfill({ json: run.state });
    }
    const body = JSON.parse(route.request().postData() ?? '{}');
    run.calls.push({ path: url.pathname, body });
    if (url.pathname.endsWith('/run/play')) {
      run.state.status = 'playing';
      run.state.ratio = body.ratio;
    } else if (url.pathname.endsWith('/run/pause')) {
      run.state.status = 'paused';
      run.state.stop_reason = 'user_paused';
    }
    return route.fulfill({ json: run.state });
  });
}

async function openDesBoard(page: Page) {
  await page.goto(base() + '/');
  await expect(page.getByTestId('desktop-home')).toBeVisible();
  await page.getByTestId('ops-entry-channel').click();
  await expect(page.getByTestId('chat-messages')).toBeVisible();
  await page.getByRole('tablist', { name: '运营频道视图' }).getByRole('button', { name: '看板' }).click();
  await expect(page.getByTestId('mom-workbench')).toBeVisible();
  await page.getByLabel('工厂 / 数据来源').selectOption({ label: '刀具磨损演练 · 仿真' });
}

test('E2E-DEMOCLOCK-SHOW: 只在演示运行显示，带“模拟 · 演示”标记与中文状态', async ({ page }) => {
  const run = fakeRun();
  await mockRun(page, run);
  await openDesBoard(page);
  const bar = page.getByTestId('demo-clock-bar');
  await expect(bar).toBeVisible();
  await expect(bar).toContainText('模拟 · 演示');
  await expect(page.getByTestId('demo-clock-time')).toHaveText('第 3 天 08:42');
  await expect(page.getByTestId('demo-clock-status')).toHaveText('演示中 · 1:15');
  await expect(page.getByTestId('demo-clock-ratio-15')).toHaveAttribute('aria-pressed', 'true');
  // 五档，没有“最快”，没有重跑/种子
  await expect(bar.getByRole('button', { name: /^1:\d+$/ })).toHaveCount(5);
  await expect(bar.getByText('最快')).toHaveCount(0);
  // 实验运行不显示
  run.state.profile = 'experiment';
  await expect(bar).toHaveCount(0, { timeout: 5000 });
});

test('E2E-DEMOCLOCK-CTRL: 调速、暂停与继续只发人点的那一下，且带当前分钟', async ({ page }) => {
  const run = fakeRun();
  await mockRun(page, run);
  await openDesBoard(page);
  await page.getByTestId('demo-clock-ratio-5').click();
  await expect(page.getByTestId('demo-clock-status')).toHaveText('演示中 · 1:5');
  await page.getByTestId('demo-clock-toggle').click();
  await expect(page.getByTestId('demo-clock-status')).toHaveText('已暂停 · 你暂停了');
  await expect(page.getByTestId('demo-clock-toggle')).toHaveText('继续');
  await page.getByTestId('demo-clock-toggle').click();
  await expect(page.getByTestId('demo-clock-status')).toHaveText(/演示中/);
  const paths = run.calls.map((c) => c.path.split('/').slice(-2).join('/'));
  expect(paths).toEqual(['run/play', 'run/pause', 'run/play']);
  expect(run.calls[0].body.ratio).toBe(5);
  expect(run.calls[0].body.expected_minute).toBe(2 * 1440 + 8 * 60 + 42);
  expect(run.calls.every((c) => typeof c.body.request_id === 'string')).toBe(true);
});

test('E2E-DEMOCLOCK-EXPIRE: 快过期提醒不自动暂停；调速会致过期时先确认', async ({ page }) => {
  const soon = { case_id: 'case-a', title: '缺刀具插单', expires_in_minutes: 10 }; // 1:15 → 40 秒
  const later = { case_id: 'case-b', title: '备用机改排', expires_in_minutes: 20 }; // 1:15 → 80 秒；1:30 → 40 秒
  const run = fakeRun({ expiring_approvals: [soon], pending_approvals: [soon, later] });
  await mockRun(page, run);
  await openDesBoard(page);
  await expect(page.getByTestId('demo-clock-expiring')).toContainText('缺刀具插单');
  await expect(page.getByTestId('demo-clock-expiring')).toContainText('40 秒');
  await expect(page.getByTestId('demo-clock-status')).toHaveText('演示中 · 1:15'); // 不自动暂停
  // 调到 1:30 会让“备用机改排”在 60 秒内过期：先确认
  await page.getByTestId('demo-clock-ratio-30').click();
  const confirm = page.getByTestId('demo-clock-confirm');
  await expect(confirm).toContainText('备用机改排');
  expect(run.calls).toHaveLength(0);
  await confirm.getByRole('button', { name: '取消' }).click();
  await expect(confirm).toHaveCount(0);
  expect(run.calls).toHaveLength(0);
  await page.getByTestId('demo-clock-ratio-30').click();
  await page.getByTestId('demo-clock-confirm').getByRole('button', { name: '仍然调速' }).click();
  await expect.poll(() => run.calls.length).toBe(1);
  expect(run.calls[0].body.ratio).toBe(30);
});

test('E2E-DEMOCLOCK-ERROR: 出错时标“截至……”，不把旧数据当最新', async ({ page }) => {
  const run = fakeRun({ status: 'error', last_error: '来源超时' });
  await mockRun(page, run);
  await openDesBoard(page);
  await expect(page.getByTestId('demo-clock-status')).toHaveText('出错 · 来源超时');
  await expect(page.getByTestId('demo-clock-asof')).toHaveText('截至第 3 天 08:42');
});

test('E2E-DEMOCLOCK-NARROW: 窄屏折行，不出现横向滚动', async ({ page }) => {
  const run = fakeRun({ expiring_approvals: [{ case_id: 'c', title: '缺刀具插单', expires_in_minutes: 10 }] });
  await mockRun(page, run);
  await openDesBoard(page); // 窄屏下左栏入口收起，先在桌面宽度进入再缩窄
  await expect(page.getByTestId('demo-clock-bar')).toBeVisible();
  await page.setViewportSize({ width: 375, height: 800 });
  await expect(page.getByTestId('demo-clock-bar')).toBeVisible();
  const overflow = await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);
  expect(overflow).toBeLessThanOrEqual(0);
});
