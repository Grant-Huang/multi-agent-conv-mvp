// #577 M3：输入框 @ 选择与回复署名（接口约定 docs/agent-mention-routing.md 第 4 节）。
// 后端 M1/M2 已合并（@ 解析、指名路由、MessageView.answered_by）；本文件只验前端。
// 测试服务（e2e/harness.mjs）里有内置 general 助手；模型是受控模拟。
import { test, expect, type Page } from '@playwright/test';

const box = (page: Page) => page.getByRole('textbox', { name: '输入消息' });

test.afterEach(async ({ page }, info) => { await page.screenshot({ path: info.outputPath('page.png'), fullPage: true }); });

test('E2E-MENTION-PICK: 输入 @ 弹出可指名助手，选中后插入 agent_id，发送后回复署名', async ({ page }) => {
  await page.goto('/');
  await page.getByRole('button', { name: '＋ 新会话', exact: true }).click();
  await box(page).click();
  await box(page).pressSequentially('@');
  // 候选列表：每项带 agent_id，含内置 general
  const list = page.getByRole('listbox', { name: '可指名的助手' });
  await expect(list).toBeVisible();
  await expect(list.locator('[data-agent-id="general"]')).toBeVisible();
  // 继续输入过滤：不匹配的助手消失
  await box(page).pressSequentially('general');
  await expect(list.locator('[data-agent-id="general"]')).toBeVisible();
  await expect(list.getByRole('option')).toHaveCount(1);
  // 选中：插入 `@general `（agent_id，带空格），列表收起
  await list.locator('[data-agent-id="general"]').click();
  await expect(box(page)).toHaveValue('@general ');
  await expect(list).toHaveCount(0);
  // 发送：回复消息旁署名“由 … 回答”，且署名里是该助手
  await box(page).pressSequentially('查一下今天的验证任务');
  const response = page.waitForResponse((r) => r.url().endsWith('/messages') && r.request().method() === 'POST');
  await page.getByRole('button', { name: '发送', exact: true }).click();
  expect((await response).ok()).toBeTruthy();
  const sign = page.getByTestId('answered-by').first();
  await expect(sign).toBeVisible({ timeout: 60_000 });
  await expect(sign).toContainText('回答');
  await expect(sign).toHaveAttribute('data-agent-id', 'general');
});

test('E2E-MENTION-UNKNOWN: @ 不存在的名字，提示并列出可指名的助手，输入框保留原文', async ({ page }) => {
  await page.goto('/');
  await page.getByRole('button', { name: '＋ 新会话', exact: true }).click();
  await box(page).fill('@不存在的助手 帮我查一下');
  await page.getByRole('button', { name: '发送', exact: true }).click();
  const hint = page.getByRole('alert').filter({ hasText: '不存在的助手' });
  await expect(hint).toBeVisible();
  // 候选来自 400 响应的 candidates，可点选替换
  await expect(hint.locator('[data-agent-id="general"]')).toBeVisible();
  // 失败回合不丢用户输入
  await expect(box(page)).toHaveValue('@不存在的助手 帮我查一下');
});
