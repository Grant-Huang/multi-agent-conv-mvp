import { test, expect, type Page } from '@playwright/test';
import { prepareWaMockArtifacts, startWaMockServer, type WaMockHandle } from './helpers/waMockServer';

/**
 * #755 S1-f ②：“设置与管理 → DES 仿真实验 → 实验运行”视图
 * （docs/mom/DES_EXPERIMENT_OPS_SPLIT.md 第 2.1 节；接口 WORLD_ADAPTER 4.6.3）。
 * 接口由第 3 线 #749 提供，合并前用 page.route 模拟；字段口径集中在 web/src/desktop/experimentRun.ts。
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

function fakeRun(over: Record<string, unknown> = {}) {
  const state: Record<string, unknown> = {
    world_id: 'w-exp',
    run_id: 'r-exp',
    profile: 'experiment',
    provenance: 'simulated',
    phase: 'live',
    status: 'idle',
    ratio: 1,
    start_minute: 0,
    committed_minute: 0,
    horizon_minute: 480,
    until_minute: null,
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
  await page.route('**/api/world/des/bind', (route) =>
    route.fulfill({ json: { world_id: 'w-exp', run_id: 'r-exp', cursor: 'c0', publish_seq: 0 } }),
  );
  await page.route('**/api/world/des/run**', async (route) => {
    const url = new URL(route.request().url());
    if (route.request().method() === 'GET') return route.fulfill({ json: run.state });
    const body = JSON.parse(route.request().postData() ?? '{}');
    run.calls.push({ path: url.pathname, body });
    if (url.pathname.endsWith('/run/play')) {
      run.state.status = 'playing';
      run.state.ratio = body.ratio;
      run.state.until_minute = body.until_minute ?? null;
    } else if (url.pathname.endsWith('/run/pause')) {
      run.state.status = 'paused';
      run.state.stop_reason = 'user_paused';
    }
    return route.fulfill({ json: run.state });
  });
  await page.route('**/api/world/des/runs/*/timeline**', (route) =>
    route.fulfill({
      json: {
        run_id: 'r-exp',
        trend: {
          series: [
            { key: 'wip', label: '在制', points: [[0, 3], [10, 5], [20, 4]] },
            { key: 'output', label: '产出', points: [[0, 0], [10, 8], [20, 15]] },
            { key: 'delay', label: '延误', points: [[0, 0], [10, 1], [20, 2]] },
            { key: 'equipment', label: '设备状态', points: [[0, 1], [10, 1], [20, 0]] },
          ],
        },
      },
    }),
  );
}

async function openExpRun(page: Page) {
  await page.goto(base() + '/');
  await page.getByTestId('ops-entry-des').click();
  await expect(page.getByTestId('des-experiment')).toBeVisible();
  await page.getByRole('tab', { name: '实验运行' }).click();
  await expect(page.getByTestId('exp-run')).toBeVisible();
}

test('E2E-EXPRUN-CTRL: 速度比含“最快”，运行到第 T 分钟停，调速与暂停只发人点的那一下', async ({ page }) => {
  const run = fakeRun();
  await mockRun(page, run);
  await openExpRun(page);
  const ratios = page.getByTestId('exp-run-ratios');
  await expect(ratios.getByRole('button')).toHaveCount(6);
  await expect(ratios.getByRole('button', { name: '最快' })).toBeVisible();
  await page.getByTestId('exp-run-ratio-max').click();
  await page.getByTestId('exp-run-until').fill('120');
  await page.getByTestId('exp-run-start').click();
  await expect(page.getByTestId('exp-run-status')).toContainText('运行中');
  await expect(page.getByTestId('exp-run-time')).toHaveText('第 1 天 00:00');
  const play = run.calls.find((c) => c.path.endsWith('/run/play'));
  expect(play?.body.ratio).toBe('max');
  expect(play?.body.until_minute).toBe(120);
  expect(play?.body.world_id).toBe('w-exp');
  expect(typeof play?.body.request_id).toBe('string');
  // 调速到 1:60
  await page.getByTestId('exp-run-ratio-60').click();
  await expect.poll(() => run.calls.filter((c) => c.path.endsWith('/run/play')).length).toBe(2);
  expect(run.calls[1].body.ratio).toBe(60);
  // 暂停
  await page.getByTestId('exp-run-toggle').click();
  await expect(page.getByTestId('exp-run-status')).toContainText('已暂停');
  expect(run.calls.at(-1)?.path.endsWith('/run/pause')).toBe(true);
});

test('E2E-EXPRUN-UNTIL: 停止分钟不合法时给出中文提示且不发请求；到点暂停显示原因', async ({ page }) => {
  const run = fakeRun({ committed_minute: 30 });
  await mockRun(page, run);
  await openExpRun(page);
  for (const bad of ['abc', '10', '9999']) {
    await page.getByTestId('exp-run-until').fill(bad);
    await page.getByTestId('exp-run-start').click();
    await expect(page.getByTestId('exp-run-error')).toContainText('分钟');
  }
  expect(run.calls).toHaveLength(0);
  await page.getByTestId('exp-run-until').fill('60');
  await page.getByTestId('exp-run-start').click();
  await expect(page.getByTestId('exp-run-error')).toHaveCount(0);
  await expect.poll(() => run.calls.length).toBe(1);
  expect(run.calls[0].body.until_minute).toBe(60);
  await expect(page.getByTestId('exp-run-status')).toContainText('运行中');
  run.state.status = 'paused';
  run.state.stop_reason = 'until_reached';
  run.state.committed_minute = 60;
  await expect(page.getByTestId('exp-run-status')).toContainText('已到设定时间');
  await expect(page.getByTestId('exp-run-time')).toHaveText('第 1 天 01:00');
});

test('E2E-EXPRUN-TREND: 画出设备状态、在制、产出、延误趋势；明示不向运营频道投递；非实验运行不可控', async ({ page }) => {
  const run = fakeRun({ status: 'playing', committed_minute: 20 });
  await mockRun(page, run);
  await openExpRun(page);
  await page.getByTestId('exp-run-start').click();
  for (const k of ['equipment', 'wip', 'output', 'delay']) {
    await expect(page.getByTestId(`exp-run-trend-${k}`)).toBeVisible();
  }
  await expect(page.getByTestId('exp-run-trend')).toContainText('在制');
  await expect(page.getByTestId('exp-run-trend')).toContainText('延误');
  await expect(page.getByTestId('exp-run')).toContainText('不向运营频道投递');
  // 运行不是实验运行：不允许在此控制
  run.state.profile = 'demo';
  await expect(page.getByTestId('exp-run-not-experiment')).toBeVisible();
  await expect(page.getByTestId('exp-run-start')).toBeDisabled();
});
