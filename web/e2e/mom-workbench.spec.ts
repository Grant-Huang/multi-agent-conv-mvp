import { test, expect } from '@playwright/test';
import { prepareWaMockArtifacts, startWaMockServer, type WaMockHandle } from './helpers/waMockServer';


/**
 * World Adapter M0-4：三入口工作台 + 事项页（E2E-WA-01 → E2E-WABIND）。
 * 定位契约见 docs/feature-map/features/world-adapter.md。
 */
test.afterEach(async ({ page }, info) => {
  await page.screenshot({ path: info.outputPath('page.png'), fullPage: true });
});


let server: WaMockHandle | undefined;
function base(): string {
  if (!server) throw new Error('mock server not started');
  return server.base;
}

test.beforeAll(async () => {
  test.setTimeout(300_000);
  prepareWaMockArtifacts();
});

test.beforeEach(async () => {
  server = await startWaMockServer(
    test.info().title.slice(0, 16).replace(/\W/g, ''),
  );
});

test.afterEach(async () => {
  if (server) {
    await server.stop();
    server = undefined;
  }
});

// #597 U-06 方案 A：看板不再是一级入口——从左栏「运营频道」进入，频道页头部切「看板」视图
async function openBoard(page: import('@playwright/test').Page) {
  await page.getByTestId('ops-entry-channel').click();
  await expect(page.getByTestId('chat-messages')).toBeVisible();
  await page.getByRole('tablist', { name: '运营频道视图' }).getByRole('button', { name: '看板' }).click();
  await expect(page.getByTestId('mom-workbench')).toBeVisible();
}

test('E2E-WABIND: 三入口打开同一事项且世界隔离', async ({ page }) => {
  await page.goto(base() + '/');
  await expect(page.getByTestId('desktop-home')).toBeVisible();
  await openBoard(page);
  await expect(page.getByRole('heading', { name: '运营看板' })).toBeVisible();

  const worldSelect = page.getByLabel('工厂 / 数据来源');
  await expect(worldSelect).toBeVisible();
  await worldSelect.selectOption({ label: '华东精加工 · 模拟' });
  await expect(worldSelect).toHaveValue('world-demo-east');
  await expect(page.getByLabel('来源类型')).toHaveText('模拟');

  await page.getByRole('button', { name: '事项 插单 A · CNC-XX 振动' }).click();
  const detail = page.getByTestId('mom-case-page');
  await expect(detail).toBeVisible();
  await expect(detail).toHaveAttribute('data-case-id', 'case-insert-a');
  await expect(detail).toContainText('案例 case-insert-a');
  await expect(detail.locator('code').first()).toHaveText('case-insert-a');

  // T-88：看板/任务/资源是看板自身入口（nav「工作台入口」），aria-pressed 表激活
  const entryTabs = page.getByRole('navigation', { name: '工作台入口' });
  await entryTabs.getByRole('button', { name: '任务', exact: true }).click();
  await expect(entryTabs.getByRole('button', { name: '任务', exact: true })).toHaveAttribute(
    'aria-pressed',
    'true',
  );
  await expect(detail).toHaveAttribute('data-case-id', 'case-insert-a');
  await page.getByRole('button', { name: '事项 插单 A · CNC-XX 振动' }).click();
  await expect(detail.locator('code').first()).toHaveText('case-insert-a');

  await entryTabs.getByRole('button', { name: '资源', exact: true }).click();
  await expect(entryTabs.getByRole('button', { name: '资源', exact: true })).toHaveAttribute(
    'aria-pressed',
    'true',
  );
  await expect(detail).toHaveAttribute('data-case-id', 'case-insert-a');
  await page.getByRole('button', { name: '事项 插单 A · CNC-XX 振动' }).click();
  await expect(detail.locator('code').first()).toHaveText('case-insert-a');
  await expect(detail).toContainText('资源缺口：设备、物料');

  // #597 U-06：看板的返回键=「返回会话流」，回到频道会话流而非桌面
  await page.getByRole('button', { name: '返回会话流', exact: true }).click();
  await expect(page.getByTestId('chat-messages')).toBeVisible();
  await openBoard(page);
  await expect(page.getByRole('heading', { name: '运营看板' })).toBeVisible();
  await expect(worldSelect).toHaveValue('world-demo-east');
  await expect(entryTabs.getByRole('button', { name: '资源', exact: true })).toHaveAttribute(
    'aria-pressed',
    'true',
  );

  await worldSelect.selectOption({ label: '刀具磨损演练 · 仿真' });
  await expect(worldSelect).toHaveValue('world-des-toolwear');
  await expect(page.getByLabel('来源类型')).toHaveText('仿真');
  await expect(page.getByTestId('mom-case-page')).toHaveCount(0);
  // 世界隔离：原世界（模拟）的插单案例不出现在仿真世界
  await expect(
    page.getByRole('button', { name: '事项 插单 A · CNC-XX 振动' }),
  ).toHaveCount(0);
  await entryTabs.getByRole('button', { name: '看板', exact: true }).click();
  await page.getByRole('button', { name: '事项 刀具磨损演练事项' }).click();
  await expect(page.getByTestId('mom-case-page')).toHaveAttribute(
    'data-case-id',
    'case-des-tool',
  );
});
