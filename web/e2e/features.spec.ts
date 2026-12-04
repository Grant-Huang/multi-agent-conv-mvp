import { test, expect, type Page } from '@playwright/test';
import { resetDesktopState } from './helpers/desktopState';
import { toggleDevMode } from './helpers/devMode';
import { readFile } from 'node:fs/promises';

async function send(page: Page, text: string) {
  await page.getByRole('textbox', { name: '输入消息' }).fill(text);
  const response = page.waitForResponse(r => r.url().endsWith('/messages') && r.request().method() === 'POST');
  await page.getByRole('button', { name: '发送', exact: true }).click();
  const result = await response;
  expect(result.ok()).toBeTruthy();
  return result.json();
}
async function complete(page: Page, id: string) {
  await expect.poll(async () => (await (await page.request.get(`/api/tasks/${id}`)).json()).task.status).toBe('COMPLETED');
  return (await (await page.request.get(`/api/tasks/${id}`)).json()).task;
}

test.beforeEach(async ({ page }) => {
  await resetDesktopState(page.request);
  await page.goto('/');
  await page.getByRole('button', { name: '＋ 新会话', exact: true }).click();
  await expect(page.locator('.msg')).toHaveCount(0);
});
test.afterEach(async ({ page }, info) => { await page.screenshot({ path: info.outputPath('page.png'), fullPage: true }); });

test('E2E-CONV: 会话刷新和隔离', async ({ page }) => {
  const out = await send(page, '你好验证');
  await expect(page.locator('.msg.assistant').last()).toContainText('你好，验证成功');
  await expect(page.locator('main')).not.toContainText('私有思考');
  await page.reload();
  await expect(page.locator('.msg.assistant').last()).toContainText('你好，验证成功');
  const messages = await (await page.request.get(`/api/conversations/${out.reply.conversation_id}/messages`)).json();
  expect(messages.at(-1).id).toBe(out.reply.id);
  await page.getByRole('button', { name: '＋ 新会话', exact: true }).click();
  await expect(page.locator('.msg')).toHaveCount(0);
  await page.getByRole('complementary', { name: '会话列表' }).getByRole('button', { name: '你好验证', exact: true }).click();
  await expect(page.locator('.msg.assistant').last()).toContainText('你好，验证成功');
});

test('E2E-FILE: 交付与真实文件下载', async ({ page }) => {
  const out = await send(page, '写验证报告');
  const task = await complete(page, out.task.id);
  expect(task.review.verdict).toBe('pass');
  const artifact = task.result.artifacts.find((a: {kind: string}) => a.kind === 'file');
  await expect(page.locator('main').getByRole('button', { name: '下载', exact: true }).first()).toBeVisible();
  const downloaded = page.waitForEvent('download');
  await page.locator('main').getByRole('button', { name: '下载', exact: true }).first().click();
  const file = await downloaded;
  expect(await readFile((await file.path())!, 'utf8')).toBe(artifact.content);
  expect(file.suggestedFilename()).toBe(artifact.name.split('/').at(-1));
  const runtime = JSON.parse(await readFile('test-results/runtime/state.json', 'utf8'));
  expect(await readFile(`${runtime.workspace}/${artifact.name}`, 'utf8')).toBe(artifact.content);
});

test('E2E-APPROVE: 审批先于执行', async ({ page }) => {
  const out = await send(page, '审批验证报告');
  expect(out.task.status).toBe('NEEDS_HUMAN');
  const before = (await (await page.request.get(`/api/tasks/${out.task.id}`)).json()).task;
  expect(before.result).toBeNull();
  await page.locator('main').getByRole('button', { name: '批准执行', exact: true }).click();
  const task = await complete(page, out.task.id);
  expect(task.result.artifacts.length).toBeGreaterThan(0);
});

test('E2E-CANCEL: 两步确认取消', async ({ page }) => {
  const out = await send(page, '慢验证任务');
  await expect.poll(async () => (await (await page.request.get(`/api/tasks/${out.task.id}`)).json()).task.status).toBe('RUNNING');
  await page.locator('main').getByRole('button', { name: '取消任务', exact: true }).click();
  expect((await (await page.request.get(`/api/tasks/${out.task.id}`)).json()).task.status).toBe('RUNNING');
  await page.locator('main').getByRole('button', { name: '确认取消', exact: true }).click();
  await expect.poll(async () => (await (await page.request.get(`/api/tasks/${out.task.id}`)).json()).task.status).toBe('CANCELLED');
});

test('E2E-DIAG: 开发者模式中的诊断与路由日志', async ({ page }) => {
  await send(page, '你好诊断验证');
  await expect(page.getByRole('tab', { name: '诊断', exact: true })).toHaveCount(0);
  await toggleDevMode(page);
  await page.getByRole('tab', { name: '诊断', exact: true }).click();
  await expect(page.getByRole('heading', { name: '后端', exact: true })).toBeVisible();
  await page.getByRole('tab', { name: '路由日志', exact: true }).click();
  const log = page.locator('.task-card.log').filter({ hasText: '你好诊断验证' }).first();
  await expect(log).toBeVisible();
  await log.locator('summary').click();
  await expect(log.locator('pre').first()).toContainText('respond');
});

test('E2E-MOBILE: 窄屏会话抽屉', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.getByRole('button', { name: '会话', exact: true }).click();
  await expect(page.getByRole('complementary', { name: '会话列表' })).toBeVisible();
  await page.getByRole('button', { name: '＋ 新会话', exact: true }).click();
  await expect(page.locator('.nav-backdrop')).toHaveCount(0);
  await send(page, '你好移动验证');
  await expect(page.locator('.msg.assistant').last()).toContainText('你好，验证成功');
});

// #596 U-22：手机端顶栏标题跟所在页面走——首页写「我的桌面」，会话页才是会话标题（此前首页也写「新会话」）。
test('E2E-MOBILE-TITLE: 窄屏首页顶栏写「我的桌面」，会话页写会话标题', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  // beforeEach 已进入一个空会话
  await expect(page.locator('.mobile-title')).toHaveText('新会话');
  await page.getByRole('button', { name: '会话', exact: true }).click();
  await page.getByRole('button', { name: /AgentDeck/ }).click();
  await expect(page.getByTestId('desktop-home')).toBeVisible();
  await expect(page.locator('.mobile-title')).toHaveText('我的桌面');
});

test('E2E-TICKER: 简短回复后接走马灯，历史从旧到新且不带步骤编号，正文在最后，运行中有指示', async ({ page }) => {
  // #315：普通模式进度行改用户语言；本用例断言「界面 = 事件原文」，须在开发者模式下运行（断言不变）
  await toggleDevMode(page);
  const out = await send(page, '写验证报告');
  await complete(page, out.task.id);
  // 期望的进度文字：按时间顺序取非助手事件，相邻重复只保留一条（与界面的进度列表规则一致）
  const events = (await (await page.request.get(`/api/tasks/${out.task.id}`)).json()).events as Array<{ kind: string; message: string }>;
  const expected: string[] = [];
  for (const e of events) {
    if (e.kind === 'assistant_message' || !e.message.trim()) continue;
    if (expected.at(-1) !== e.message) expected.push(e.message);
  }
  expect(expected.length).toBeGreaterThan(1);

  // 走马灯挂在任务的第一条消息（简短回复）下面；最终正文在它之后，且不在走马灯里
  const ackBubble = page.locator('main .msg.assistant').first().locator('.bubble');
  const ticker = ackBubble.locator('.ticker');
  await expect(ticker).toHaveCount(1);
  const finalBubble = page.locator('main .msg.assistant').last().locator('.bubble');
  await expect(finalBubble.locator('.ticker')).toHaveCount(0);
  expect((await ticker.boundingBox())!.y).toBeLessThan((await finalBubble.boundingBox())!.y);

  // 收起时只显示最新一行
  const line = ticker.locator('.ticker-line');
  await expect(line.locator('.ticker-text')).toHaveText(expected.at(-1)!);

  // 展开：从旧到新，每行都是工作内容，没有"第 N 步"前缀
  await line.click();
  const items = await ticker.locator('.ticker-history li').allTextContents();
  expect(items).toEqual(expected);
  for (const t of items) expect(t).not.toMatch(/^第\s*\d+\s*步/);

  // 走马灯背景与正文一致；字体比正文小
  const tickerBg = await ticker.evaluate((el) => getComputedStyle(el).backgroundColor);
  const bodyBg = await ackBubble.evaluate((el) => getComputedStyle(el).backgroundColor);
  expect(tickerBg).toBe(bodyBg);
  const tickerFont = await line.locator('.ticker-text').evaluate((el) => parseFloat(getComputedStyle(el).fontSize));
  const bodyFont = await ackBubble.evaluate((el) => parseFloat(getComputedStyle(el).fontSize));
  expect(tickerFont).toBeLessThan(bodyFont);

  // 完成后没有运行指示
  await expect(page.locator('main .ticker-spin')).toHaveCount(0);

  // 运行中：走马灯行最右侧有动画 SVG；取消后指示消失
  await page.getByRole('button', { name: '＋ 新会话', exact: true }).click();
  const slow = await send(page, '慢验证任务');
  await expect.poll(async () => (await (await page.request.get(`/api/tasks/${slow.task.id}`)).json()).task.status).toBe('RUNNING');
  const spin = page.locator('main .ticker-spin');
  await expect(spin).toBeVisible();
  expect(await spin.evaluate((el) => getComputedStyle(el).animationName)).not.toBe('none');
  const row = (await page.locator('main .ticker-line').boundingBox())!;
  const mark = (await spin.boundingBox())!;
  expect(mark.x + mark.width).toBeGreaterThanOrEqual(row.x + row.width - 2);
  await page.locator('main').getByRole('button', { name: '取消任务', exact: true }).click();
  await page.locator('main').getByRole('button', { name: '确认取消', exact: true }).click();
  await expect.poll(async () => (await (await page.request.get(`/api/tasks/${slow.task.id}`)).json()).task.status).toBe('CANCELLED');
  await expect(page.locator('main .ticker-spin')).toHaveCount(0);
});

test('E2E-FAILCARD: 失败任务的执行历史从旧到新、无编号，失败原因并入历史末尾', async ({ page }) => {
  const out = await send(page, '失败验证任务');
  await expect.poll(async () => (await (await page.request.get(`/api/tasks/${out.task.id}`)).json()).task.status).toBe('FAILED');
  const detail = await (await page.request.get(`/api/tasks/${out.task.id}`)).json();
  const reason: string = detail.task.result.errors.join('；');
  expect(reason.length).toBeGreaterThan(0);

  // 期望的历史：非助手事件按时间顺序、相邻重复只留一条；末尾的"任务结束：FAILED"换成失败原因
  const expected: string[] = [];
  for (const e of detail.events as Array<{ kind: string; message: string }>) {
    if (e.kind === 'assistant_message' || !e.message.trim()) continue;
    if (expected.at(-1) !== e.message) expected.push(e.message);
  }
  expected[expected.length - 1] = reason;

  // 走马灯挂在简短回复下，失败态；收起时那一行只显示历史的最新一条（即失败原因）
  const ticker = page.locator('main .msg.assistant').first().locator('.bubble .ticker');
  await expect(ticker).toHaveClass(/is-failed/);
  const line = ticker.locator('.ticker-line');
  await expect(line.locator('.ticker-text')).toHaveText(expected.at(-1)!);

  // 展开：从旧到新，无编号列表（UL 且不显示序号）
  await line.click();
  const items = await ticker.locator('.ticker-history li').allTextContents();
  expect(items).toEqual(expected);
  expect(await ticker.locator('.ticker-history').evaluate((el) => el.tagName)).toBe('UL');
  expect(await ticker.locator('.ticker-history').evaluate((el) => getComputedStyle(el).listStyleType)).toBe('none');

  // 不再有单独的错误段和"失败"状态行
  await expect(page.locator('main .task-reason')).toHaveCount(0);
  await expect(page.locator('main .task-status.s-failed')).toHaveCount(0);
});

test('E2E-ACK: 简短回复完整显示用户意图，不截断', async ({ page }) => {
  // 超过 80 字的意图，结尾带标记：截断时标记会丢失
  const goal = '写验证报告：' + '请覆盖中期选举对科技股的影响，并逐条列出依据来源；'.repeat(4) + '结尾标记ACK-END';
  expect(goal.length).toBeGreaterThan(80);
  const out = await send(page, goal);
  await complete(page, out.task.id);
  const ack = page.locator('main .msg.assistant').first().locator('.bubble');
  await expect(ack).toContainText('结尾标记ACK-END');
  await expect(ack).not.toContainText('…');
});

test('E2E-ASSIGN: 任务卡显示执行者', async ({ page }) => {
  const out = await send(page, '写执行者验证报告');
  await complete(page, out.task.id);
  const card = page.locator('.task-card').filter({ hasText: '写执行者验证报告' });
  // 标题行（不展开）就能看到是哪个 agent 在做
  await expect(card.locator('.task-head')).toContainText('General Agent');
  await card.locator('.task-head').click();
  const section = card.locator('section.section').filter({ has: page.getByRole('heading', { name: '执行者', exact: true }) });
  await expect(section).toContainText('General Agent');
  await expect(section).toContainText('主力');
  await expect(section).toContainText('本机');
});

test('E2E-APPROVEINFO: 待批准卡片说明交给谁、预计用什么、为什么要批', async ({ page }) => {
  const out = await send(page, '审批说明验证');
  expect(out.task.status).toBe('NEEDS_HUMAN');
  // 对话区的待批准卡片，批准前就能看到
  const info = page.locator('main .approval-info');
  await expect(info).toContainText('将交给');
  await expect(info).toContainText('General Agent');
  await expect(info).toContainText('write_file');
  await expect(info).toContainText('风险等级 High');
  await expect(page.locator('main').getByRole('button', { name: '批准执行', exact: true })).toBeVisible();
});

test('E2E-REV: 审查待验收后判定通过', async ({ page }) => {
  const out = await send(page, '人工验收验证报告');
  await expect.poll(async () => (await (await page.request.get(`/api/tasks/${out.task.id}`)).json()).task.status).toBe('NEEDS_HUMAN');
  const before = (await (await page.request.get(`/api/tasks/${out.task.id}`)).json()).task;
  expect(before.result).not.toBeNull();
  await expect(page.locator('main')).toContainText('待验收');
  await page.locator('main').getByRole('button', { name: '判定通过', exact: true }).click();
  const task = await complete(page, out.task.id);
  expect(task.status).toBe('COMPLETED');
  await expect(page.locator('main')).toContainText(/已完成|任务已完成/);
});

test('E2E-TPL: 报价单模板拆分可见并汇合完成', async ({ page }) => {
  const out = await send(page, '按报价单模板出具报价：序列号 SN-E2E，交期两周');
  expect(out.task.fanout_kind).toBe('root');
  expect(out.task.template_id).toBe('quote');
  const parentCard = page.locator('.task-card[data-fanout="root"]');
  await expect(parentCard).toBeVisible();
  await expect(parentCard.locator('.fanout-tag')).toContainText('模板·quote');
  await expect.poll(async () => {
    const list = await (await page.request.get(`/api/tasks?conversation_id=${out.task.conversation_id}`)).json();
    return list.filter((t: { fanout_kind?: string }) => t.fanout_kind === 'branch').length;
  }).toBe(3);
  await expect(page.locator('.task-card[data-fanout="branch"]')).toHaveCount(3);
  const task = await complete(page, out.task.id);
  expect(task.status).toBe('COMPLETED');
  expect(task.result?.summary ?? '').toMatch(/damage|parts|history/);
  await expect(page.locator('main .msg.assistant').last()).toBeVisible();
});

// UXFIX-S（#347）：本人历史消息的「删除」与「更正」入口（后端 #346 片3/片4a 已有接口）。
// 删除=真删除（刷新后仍无，检索不再命中）；更正=单独注记，原文不改写；助手消息无入口。
async function historyHits(page: Page, q: string) {
  const r = await page.request.get('/api/desktop/v1/history/search?q=' + encodeURIComponent(q));
  expect(r.ok()).toBeTruthy();
  return (await r.json()).results as Array<{ msg_id: string; correction: string | null }>;
}

test('E2E-MSGDEL: 本人消息可删除，刷新后仍无，检索不再命中', async ({ page }) => {
  const marker = '删除验证' + Date.now();
  await send(page, '你好' + marker);
  const bubble = page.locator('main .msg.user', { hasText: marker });
  await expect(bubble).toHaveCount(1);
  await expect(page.locator('main .msg.assistant').last()).toBeVisible();
  expect((await historyHits(page, marker)).length).toBeGreaterThan(0);
  // 助手消息没有删除 / 更正入口
  await expect(page.locator('main .msg.assistant [data-testid="msg-delete"]')).toHaveCount(0);
  await expect(page.locator('main .msg.assistant [data-testid="msg-correct"]')).toHaveCount(0);

  await bubble.hover();
  const del = bubble.getByTestId('msg-delete');
  await del.click(); // 第一次点击只进入确认
  await expect(bubble).toHaveCount(1);
  await del.click();
  await expect(page.locator('main .msg.user', { hasText: marker })).toHaveCount(0);
  expect(await historyHits(page, marker)).toHaveLength(0);
  await page.reload();
  await expect(page.locator('main .msg.user', { hasText: marker })).toHaveCount(0);
});

test('E2E-MSGCORR: 更正只加注记，原文不改写，检索带出更正', async ({ page }) => {
  const marker = '更正验证' + Date.now();
  await send(page, '你好' + marker);
  const bubble = page.locator('main .msg.user', { hasText: marker });
  await expect(bubble).toHaveCount(1);
  await bubble.hover();
  await bubble.getByTestId('msg-correct').click();
  await bubble.getByTestId('msg-correct-input').fill('我其实想问的是另一件事');
  await bubble.getByTestId('msg-correct-save').click();
  await expect(bubble.getByTestId('msg-correction')).toContainText('我其实想问的是另一件事');
  await expect(bubble).toContainText(marker); // 原文不改写
  const hit = (await historyHits(page, marker))[0];
  expect(hit.correction).toBe('我其实想问的是另一件事');
});

// #347：更正注记刷新后仍在气泡下显示（消息列表接口带出 correction）。
test('E2E-MSGCORR-RELOAD: 更正后刷新页面，气泡下仍显示更正注记', async ({ page }) => {
  const marker = '更正刷新' + Date.now();
  await send(page, '你好' + marker);
  const bubble = page.locator('main .msg.user', { hasText: marker });
  await expect(bubble).toHaveCount(1);
  await bubble.hover();
  await bubble.getByTestId('msg-correct').click();
  await bubble.getByTestId('msg-correct-input').fill('刷新后也要看得到');
  await bubble.getByTestId('msg-correct-save').click();
  await expect(bubble.getByTestId('msg-correction')).toContainText('刷新后也要看得到');

  // 刷新：本地状态没了，必须由服务端带出
  await page.reload();
  const again = page.locator('main .msg.user', { hasText: marker });
  await expect(again).toHaveCount(1);
  await expect(again.getByTestId('msg-correction')).toContainText('刷新后也要看得到');
  await expect(again).toContainText(marker); // 原文不改写
});

// E2E-BRAND（AgentOne）已由下面的 E2E-BRAND-DECK 取代：用户决定 D-63 把产品名改为 AgentDeck，旧断言的前提不再成立；
// 登记见 docs/testing/cases/E2E-BRAND.yaml（保留文件作历史，标为已取代）。
// #697（决定 2026-12-04-agentdeck-name-and-desk-modes，D-63）：用户看得见的产品名改为 AgentDeck，取代 E2E-BRAND（AgentOne）。
// 只检查用户看得见的名字：页面标题、品牌按钮、页面可见文字、README 首行；代码标识（agentnexus 二进制、数据库、日志文件名等）不在范围（D-63·2）。
test('E2E-BRAND-DECK: 产品名为 AgentDeck（标题、界面、README）', async ({ page }) => {
  await page.goto('/');
  await expect(page).toHaveTitle(/AgentDeck/);
  await expect(page).not.toHaveTitle(/AgentOne|AgentNexus/);
  await expect(page.getByRole('button', { name: /AgentDeck/ })).toBeVisible();
  // 首页与会话页的可见文字都不出现旧名
  for (const old of ['AgentOne', 'AgentNexus']) expect(await page.locator('body').innerText()).not.toContain(old);
  await page.getByRole('button', { name: '＋ 新会话', exact: true }).click();
  for (const old of ['AgentOne', 'AgentNexus']) expect(await page.locator('body').innerText()).not.toContain(old);
  const readme = await readFile(new URL('../../README.md', import.meta.url), 'utf8');
  expect(readme.split('\n')[0]).toContain('AgentDeck');
  expect(readme).not.toContain('AgentOne'); // README 里可以写“AgentNexus 系列”，但不再出现上一个名字
});

// #596 U-12：模型地址、结构化模式、agent 明细从左栏移到「设置 → 连接与能力」。
test('E2E-CONNDETAIL-SET: 左栏只留一句状态，详情在设置里', async ({ page }) => {
  await expect(page.getByText(/连接正常/)).toBeVisible();
  await expect(page.getByRole('button', { name: /连接详情/ })).toHaveCount(0);
  await expect(page.locator('.health')).not.toContainText('json_schema');

  await page.getByTestId('open-settings').click();
  await page.getByTestId('settings-cat-connect').click();
  // 正式界面只给白话；模型地址、结构化模式等技术行只在开发者模式显示（#596 验收条件 2）
  await expect(page.getByTestId('connection-details')).toBeVisible();
  await expect(page.getByTestId('connection-details')).not.toContainText('结构化');
  await page.getByTestId('dev-mode-toggle').click();
  await expect(page.getByTestId('connection-details')).toContainText('结构化');
});

// #596 U-07 / D2：和助理说话的入口 4 → 2，「我的助理」不再有带对话输入的弹窗（点名字回首页并定位到「为你关注」，
// 见 E2E-ASSTCHIP）；会话页右栏没有「助手」页签，助手管理与助理自身设置都在「设置与管理」里。
test('E2E-NAVASSIST: 助理名不再弹对话面板，右栏无「助手」页签，设置里仍可管理', async ({ page }) => {
  // beforeEach 已进入一个空会话：右栏没有「助手」页签
  await expect(page.getByRole('tab', { name: '助手', exact: true })).toHaveCount(0);
  await page.getByTestId('assistant-chip').click();
  await expect(page.getByTestId('assistant-panel')).toHaveCount(0);
  await expect(page.getByTestId('assistant-panel-input')).toHaveCount(0);
  await expect(page.getByTestId('desktop-home')).toBeVisible();
  // 助理自身设置在「设置与管理 → 我的 AI 助理」
  await page.getByTestId('open-settings').click();
  await page.getByTestId('settings-cat-assistant').click();
  await expect(page.getByTestId('settings-assistant')).toBeVisible();
  // 助手管理仍在设置的「连接与能力」里
  await page.getByTestId('settings-back').click();
  await page.getByTestId('settings-cat-connect').click();
  await expect(page.getByRole('region', { name: '助手列表' })).toBeVisible();
});

// #596 U-05：「开发者模式」开关从会话页右栏移进「设置与管理 → 连接与能力」，正式界面默认看不到入口。
test('E2E-DEVMODE-SET: 开发者模式开关在设置里，会话页没有', async ({ page }) => {
  // beforeEach 已进入一个空会话：右栏页签可见，但没有开关按钮，也没有开发者页签
  // 正常模式右栏没有页签行（只剩任务进度一个面板，#596 U-08）；页签只在开发者模式出现
  await expect(page.locator('aside.side [role="tablist"]')).toHaveCount(0);
  await expect(page.getByRole('button', { name: /开发者模式/ })).toHaveCount(0);
  for (const name of ['内省', '节点', '诊断', '路由日志']) await expect(page.getByRole('tab', { name })).toHaveCount(0);

  await page.getByTestId('open-settings').click();
  await page.getByTestId('settings-cat-connect').click();
  const toggle = page.getByTestId('dev-mode-toggle');
  await expect(toggle).toHaveAttribute('aria-pressed', 'false');
  await toggle.click();
  await expect(toggle).toHaveAttribute('aria-pressed', 'true');

  await page.keyboard.press('Escape');
  await page.keyboard.press('Escape');
  for (const name of ['内省', '节点', '诊断', '路由日志']) await expect(page.getByRole('tab', { name })).toBeVisible();

  await page.getByTestId('open-settings').click();
  await page.getByTestId('settings-cat-connect').click();
  await page.getByTestId('dev-mode-toggle').click();
  await page.keyboard.press('Escape');
  await page.keyboard.press('Escape');
  for (const name of ['内省', '节点', '诊断', '路由日志']) await expect(page.getByRole('tab', { name })).toHaveCount(0);
});

// #596 U-10 + U-08：入口去重。「我的桌面」按钮删除（品牌名即回首页）；
// 「任务」只留左栏，会话页右栏不再有名为「任务」的页签，默认直接显示本会话任务进度。
test('E2E-NAVDEDUP: 左栏无「我的桌面」，会话页右栏无「任务」页签', async ({ page }) => {
  // beforeEach 已进入一个空会话
  await expect(page.getByRole('tab', { name: '任务', exact: true })).toHaveCount(0);
  // 正常模式右栏只有任务进度一个面板，不出现页签行
  await expect(page.locator('aside.side [role="tablist"]')).toHaveCount(0);
  // 默认直接显示本会话任务进度（空会话：占位说明）
  await expect(page.locator('aside.side')).toContainText('还没有任务');

  const sidebar = page.getByRole('complementary', { name: '会话列表' });
  await expect(sidebar.getByRole('button', { name: '我的桌面', exact: true })).toHaveCount(0);
  // 左栏「任务」仍是全局入口
  await expect(sidebar.getByTestId('open-tasks')).toBeVisible();
  // 品牌名是回首页的唯一入口
  await page.getByTestId('brand-home').click();
  await expect(page.getByTestId('desktop-home')).toBeVisible();
});

// #347 / #534（CH-G1 可说明性）：回答下方「本次参考了」展开本次回答用到的记忆与资料；
// 没有来源时明确说没有，不假装有。用户自己的消息没有该入口。
test('E2E-MATERIALS: 回答可展开「本次参考了」，没有来源时明确说明', async ({ page }) => {
  const marker = '来源验证' + Date.now();
  await send(page, '你好' + marker);
  const answer = page.locator('main .msg.assistant').last();
  await expect(answer).toBeVisible();
  // 用户消息没有入口
  await expect(page.locator('main .msg.user [data-testid="msg-materials-toggle"]')).toHaveCount(0);

  const toggle = answer.getByTestId('msg-materials-toggle');
  await expect(toggle).toHaveText(/本次参考了/);
  await expect(toggle).toHaveAttribute('aria-expanded', 'false');
  await toggle.click();
  await expect(toggle).toHaveAttribute('aria-expanded', 'true');
  const panel = answer.getByTestId('msg-materials');
  await expect(panel).toBeVisible();
  // 要么列出来源，要么明确写没有——不允许空白面板
  await expect(panel).toContainText(/这次回答没有用到记忆或历史资料|来源/);
  await toggle.click();
  await expect(panel).toHaveCount(0);
});

// #596 U-23：左栏「任务」打开的侧栏要有边距，「任务 关闭」不贴边框。
test('E2E-TASKSPAD: 任务侧栏标题与关闭按钮不贴边', async ({ page }) => {
  await page.getByTestId('open-tasks').click();
  const panel = page.getByTestId('tasks-side');
  await expect(panel).toBeVisible();
  const aside = page.getByRole('complementary', { name: '任务与状态' });
  const a = (await aside.boundingBox())!;
  const close = (await page.getByRole('button', { name: '关闭任务面板' }).boundingBox())!;
  const title = (await panel.locator('.settings-crumb, .desktop-panel-head h2').first().boundingBox())!;
  expect(title.x - a.x, '标题距左边框').toBeGreaterThanOrEqual(8);
  expect(a.x + a.width - (close.x + close.width), '关闭按钮距右边框').toBeGreaterThanOrEqual(8);
});
