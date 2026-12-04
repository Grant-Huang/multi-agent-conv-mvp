import type { Page } from '@playwright/test';

/** #596 U-05：开发者模式开关已移进「设置与管理 → 连接与能力」；用例经此入口切换（断言不变）。 */
export async function toggleDevMode(page: Page) {
  await page.getByTestId('open-settings').click();
  await page.getByTestId('settings-cat-connect').click();
  await page.getByTestId('dev-mode-toggle').click();
  await page.keyboard.press('Escape');
  await page.keyboard.press('Escape');
}
