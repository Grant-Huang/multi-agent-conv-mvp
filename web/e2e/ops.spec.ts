import { test, expect, type Page, type APIRequestContext } from '@playwright/test';
import { spawn, execFileSync, type ChildProcess } from 'node:child_process';
import { mkdtempSync, mkdirSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { fileURLToPath } from 'node:url';
import path from 'node:path';

// 运营桌面与运营频道（docs/mom/OPS_DESK.md，DECISIONS 56–58）。
// 开启 [mom] chat_bridge 的实例每个用例单独启动在 18791（避免卡片、小时上限在用例间累积）；
// E2E-OPSOFF 使用默认 harness（18787，未配置 [mom]，开关默认关闭）。
const root = fileURLToPath(new URL('../../', import.meta.url));
const on = 'http://127.0.0.1:18791';
const CHANNEL = 'ops-channel';
let dist = '';
let work = '';
let child: ChildProcess | undefined;
let logs = '';

test.beforeAll(async () => {
  test.setTimeout(300_000);
  execFileSync('cargo', ['build', '--locked', '--bin', 'agentnexus'], { cwd: root, env: { ...process.env, CARGO_TARGET_DIR: 'target' }, stdio: 'pipe' });
  work = mkdtempSync(path.join(tmpdir(), 'ops-browser-'));
  dist = path.join(work, 'dist');
  // 前端构建到临时目录，不覆盖默认 harness 正在使用的 web/dist
  execFileSync('npx', ['vite', 'build', '--outDir', dist, '--emptyOutDir'], { cwd: path.join(root, 'web'), stdio: 'pipe' });
});

async function startServer(name: string) {
  const dir = mkdtempSync(path.join(work, `${name}-`));
  const workspace = path.join(dir, 'workspace');
  mkdirSync(workspace, { recursive: true });
  const config = path.join(dir, 'config.toml');
  // 模型地址指向不可用端口：运营频道若误触发模型回复，会在界面或任务里留下痕迹
  writeFileSync(config, [
    '[server]', 'bind="127.0.0.1:18791"', `db_path=${JSON.stringify(path.join(dir, 'app.db'))}`, `static_dir=${JSON.stringify(dist)}`,
    '[llm]', 'base_url="http://127.0.0.1:1/v1"', 'model="unused"', 'max_retries=0', 'timeout_secs=2',
    '[agents.general]', `workspace_dir=${JSON.stringify(workspace)}`, 'websearch_command=""',
    '[agents.coding]', 'enabled=false',
    '[acp]', 'auto_detect=false',
    '[nodes]', 'discovery=false',
    // #365 收口后 fixture/reset 在 test_fixtures 门内；本实例是测试夹具实例，必须开门（E2E-ADREAD 播种快照卡用）
    '[desktop]', 'test_fixtures=true',
    '[mom]', 'chat_bridge=true', 'ops_merge_secs=1', 'ops_hourly_cap=10',
    '[logging]', `dir=${JSON.stringify(path.join(dir, 'logs'))}`,
  ].join('\n'));
  logs = '';
  child = spawn(path.join(root, 'target/debug/agentnexus'), [config], { cwd: root, stdio: ['ignore', 'pipe', 'pipe'] });
  child.stdout?.on('data', c => { logs += c.toString(); });
  child.stderr?.on('data', c => { logs += c.toString(); });
  const handle = child;
  await expect.poll(async () => {
    if (handle.exitCode !== null) throw Error(logs);
    try { return (await fetch(on + '/api/health')).status; } catch { return 0; }
  }, { timeout: 30_000 }).toBe(200);
}
async function stopServer() {
  const handle = child;
  child = undefined;
  if (handle && handle.exitCode === null) {
    await new Promise<void>(resolve => { const t = setTimeout(() => handle.kill('SIGKILL'), 7000); handle.once('exit', () => { clearTimeout(t); resolve(); }); handle.kill('SIGINT'); });
  }
  const out = path.join(root, 'web/test-results/ops');
  mkdirSync(out, { recursive: true });
  writeFileSync(path.join(out, 'server.log'), logs);
}
test.beforeEach(async () => {
  if (!test.info().title.startsWith('E2E-OPSOFF')) await startServer(test.info().title.slice(0, 12).replace(/\W/g, ''));
});
test.afterEach(async () => { await stopServer(); });

const mom = (p: string) => `${on}/mom/api/mom${p}`;
const unwrap = (j: any) => j.data ?? j;
async function scenario(request: APIRequestContext): Promise<string> {
  const r = await request.post(mom('/scenarios/s1'));
  expect(r.ok(), await r.text()).toBeTruthy();
  return unwrap(await r.json()).case_id;
}
async function command(request: APIRequestContext, id: string, body: object) {
  const r = await request.post(mom(`/cases/${id}/commands`), { data: body });
  expect(r.ok(), await r.text()).toBeTruthy();
}
// 触发安全联锁：案例进入受阻，引擎发出 SafetyBlocked
async function trip(request: APIRequestContext, batch: string, n = 0) {
  return request.post(mom('/events'), {
    data: { id: `${batch}-trip-${n}`, scenario: 's1', kind: 'vibration', source: 'EAM', occurred_at: 900 + n, batch, customer: 'A', asset: 'CNC-XX', payload: { line: 'Line-B', safety_trip: true } },
  });
}
async function seedBlocked(request: APIRequestContext, batch: string) {
  const r = await trip(request, batch);
  expect(r.ok(), await r.text()).toBeTruthy();
}
async function seedClosed(request: APIRequestContext) {
  const id = await scenario(request);
  const view = unwrap(await (await request.get(mom(`/cases/${id}`))).json());
  await command(request, id, { command: 'approve', scope: 'production', plan_revision: view.plan_revision, actor: 'supervisor' });
  await command(request, id, { command: 'execute', scope: 'production' });
  await command(request, id, { command: 'advance', minutes: 5 });
  await command(request, id, { command: 'close' });
  return id;
}
async function openDesk(page: Page) {
  await page.goto(on + '/');
  await page.getByTestId('ops-entry-desk').click();
  await expect(page.getByTestId('ops-strip')).toBeVisible();
}
const strip = (page: Page) => page.getByTestId('ops-strip');
const rows = (page: Page) => page.getByTestId('ops-row');
async function openChannel(page: Page) {
  await page.goto(on + '/');
  // 旧壳=会话列表按钮（selectConversation，触发 opsRead 清零）；新壳同名入口在「最近工作」导航
  await page.getByRole('navigation', { name: '最近工作' }).getByRole('button', { name: /运营频道/ }).click();
}
const channelMessages = async (request: APIRequestContext) => (await (await request.get(`${on}/api/conversations/${CHANNEL}/messages`)).json()) as unknown[];

test('E2E-OPSDESK: 桌面按风险排序，待批准置顶，已完成折叠，数据标模拟，桌面不能批准', async ({ page, request }) => {
  const pending = await scenario(request);
  await seedBlocked(request, 'OPS-BLOCKED-1');
  const closed = await seedClosed(request);
  await openDesk(page);
  // 厂况条数字与事项一致
  await expect(strip(page)).toContainText('待批准 1');
  await expect(strip(page)).toContainText('受阻 1');
  // 待批准置顶，其次受阻
  await expect(rows(page).first()).toContainText(pending);
  await expect(rows(page).nth(1)).toContainText('受阻');
  // 已完成默认折叠，但保留总数；已完成案例不在可见事项行中
  await expect(page.getByRole('button', { name: /已完成.*1/ })).toBeVisible();
  await expect(rows(page).filter({ hasText: closed })).toHaveCount(0);
  // 每行有“模拟”标识，且只有一个主操作
  for (const row of await rows(page).all()) {
    await expect(row).toContainText('模拟');
    await expect(row.getByRole('button')).toHaveCount(1);
  }
  await expect(rows(page).first().getByRole('button', { name: '在频道中处理' })).toBeVisible();
  // 桌面没有批准入口
  await expect(page.getByRole('button', { name: /^批准（方案修订/ })).toHaveCount(0);
  await expect(page.getByRole('button', { name: '批准执行' })).toHaveCount(0);
  // 筛选选择在刷新后保持
  await page.getByRole('button', { name: '待我批准' }).click();
  await expect(page.getByRole('button', { name: '待我批准' })).toHaveAttribute('aria-pressed', 'true');
  await page.reload();
  await page.getByTestId('ops-entry-desk').click();
  await expect(page.getByTestId('ops-strip')).toBeVisible();
  await expect(page.getByRole('button', { name: '待我批准' })).toHaveAttribute('aria-pressed', 'true');
});

test('E2E-OPSDRAWER: 详情抽屉按六个业务问题展示，原始数据折叠，关闭后回到触发位置', async ({ page, request }) => {
  const pending = await scenario(request);
  await openDesk(page);
  const row = rows(page).filter({ hasText: pending }).first();
  await row.click();
  const drawer = page.getByRole('dialog', { name: '事项详情' });
  await expect(drawer).toBeVisible();
  for (const h of ['发生了什么与影响', '责任', '方案与前提', '缺什么', '进展与下次反馈', '凭什么算解决']) {
    await expect(drawer.getByRole('heading', { name: h })).toBeVisible();
  }
  // 原始数据默认折叠
  await expect(drawer.getByText('projection_seq')).toBeHidden();
  await drawer.getByText('原始数据').click();
  await expect(drawer.getByText('projection_seq')).toBeVisible();
  // 抽屉里也没有批准按钮
  await expect(drawer.getByRole('button', { name: /^批准（方案修订/ })).toHaveCount(0);
  await page.keyboard.press('Escape');
  await expect(drawer).toBeHidden();
  await expect(row).toBeFocused();
});

test('E2E-OPSCHANNEL: P0 事件在运营频道只出一张卡并就地更新，未读计数，无模型回复无任务', async ({ page, request }) => {
  const id = await scenario(request);
  await page.goto(on + '/');
  // T-88 侧栏徽标与会话项徽标同名；业务断言指会话列表内的频道未读
  await expect(page.getByRole('navigation', { name: '最近工作' }).getByTestId('ops-unread')).toHaveText('1');
  await openChannel(page);
  const cards = page.getByTestId('ops-card').filter({ hasText: id });
  await expect(cards).toHaveCount(1);
  await expect(cards.first()).toContainText('模拟');
  // 打开频道后未读清零
  await expect(page.getByTestId('ops-unread')).toHaveCount(0);
  // 同一案例状态变化（被批准）：仍是一张卡，内容更新，频道消息条数不变
  const before = (await channelMessages(request)).length;
  const view = unwrap(await (await request.get(mom(`/cases/${id}`))).json());
  await command(request, id, { command: 'approve', scope: 'production', plan_revision: view.plan_revision, actor: 'supervisor' });
  await expect(cards.first()).toContainText('supervisor');
  await expect(cards).toHaveCount(1);
  expect((await channelMessages(request)).length).toBe(before);
  // 不触发模型回复，不创建任务
  await expect(page.locator('.msg.assistant:not([data-testid="ops-card"])')).toHaveCount(0);
  const tasks = await (await request.get(`${on}/api/tasks?conversation_id=${CHANNEL}`)).json();
  expect(tasks).toHaveLength(0);
});

test('E2E-OPSNOISE: 超过小时上限合并成汇总卡，同案例重复观测不新增消息，桌面保留全部', async ({ page, request }) => {
  // 先让一个案例有卡，再对它重复上报观测：只更新原卡，不新增频道消息
  const same = 'OPS-NOISE-SAME';
  await seedBlocked(request, same);
  await expect.poll(async () => (await channelMessages(request)).length).toBe(1);
  await page.waitForTimeout(2500);
  for (let i = 1; i <= 10; i++) await trip(request, same, i);
  await page.waitForTimeout(2500);
  expect((await channelMessages(request)).length).toBe(1);
  // 再来 12 个新案例：连同上面一个共 13 个，每小时上限 10 张，其余 3 个并入汇总卡
  const ids: string[] = [];
  for (let i = 0; i < 12; i++) ids.push(await scenario(request));
  await openChannel(page);
  await expect(page.getByTestId('ops-card')).toHaveCount(10);
  await expect(page.getByTestId('ops-summary')).toContainText('另有 3 条');
  // 桌面仍能看到全部 13 个事项，没有静默丢弃
  await page.getByTestId('ops-entry-desk').click();
  await expect(page.getByTestId('ops-strip')).toBeVisible();
  await expect(rows(page)).toHaveCount(13);
  for (const id of ids) await expect(rows(page).filter({ hasText: id })).toHaveCount(1);
});

test('E2E-OPSAPPROVE: 桌面进频道后在卡上批准，卡与引擎同步，桌面无批准按钮', async ({ page, request }) => {
  const id = await scenario(request);
  await openDesk(page);
  const row = rows(page).filter({ hasText: id }).first();
  await row.getByRole('button', { name: '在频道中处理' }).click();
  const card = page.getByTestId('ops-card').filter({ hasText: id });
  await expect(card).toBeVisible();
  // #597 U-16/U-18 新行为断言：卡面白话紧急程度（无 P0 编号）、约束直接显示、
  // 无「约束见下方」空指句、无「责任：」人名行（单人化）
  await expect(card).toContainText('紧急');
  await expect(card).not.toContainText('P0');
  await expect(card).toContainText('约束：');
  await expect(card).toContainText('不得绕过安全联锁');
  await expect(card).not.toContainText('约束见下方');
  await expect(card).not.toContainText('责任：');
  await expect(card.getByRole('button', { name: /^批准（方案修订/ })).toBeVisible();
  await card.getByRole('button', { name: /^批准（方案修订/ }).click();
  await expect(card).toContainText('supervisor');
  await expect(card.getByRole('button', { name: /^批准（方案修订/ })).toHaveCount(0);
  const view = unwrap(await (await request.get(mom(`/cases/${id}`))).json());
  const approved = JSON.stringify(view.decision_inbox ?? view);
  expect(approved).toContain('supervisor');
  await page.getByTestId('ops-entry-desk').click();
  await expect(page.getByTestId('ops-strip')).toBeVisible();
  await expect(page.getByRole('button', { name: /^批准（方案修订/ })).toHaveCount(0);
  await expect(page.getByRole('button', { name: '批准执行' })).toHaveCount(0);
});

// INTENT-027（Issue #340）：批准即执行——频道卡批准后引擎按批准自动执行，不设单独执行入口。
test('E2E-OPSAUTOEXEC: 频道卡批准即自动执行，卡片与桌面显示真实执行状态', async ({ page, request }) => {
  const id = await scenario(request);
  await openDesk(page);
  const row = rows(page).filter({ hasText: id }).first();
  await row.getByRole('button', { name: '在频道中处理' }).click();
  const card = page.getByTestId('ops-card').filter({ hasText: id });
  await expect(card).toBeVisible();
  // 批准即执行：点批准后案例自动进入核验，全程只点卡片按钮，不调用执行 API
  await card.getByRole('button', { name: /^批准（方案修订/ }).click();
  await expect(card).toContainText('核验中');
  await expect(card.getByTestId('execution-receipt')).toBeVisible();
  // 引擎侧：动作已派发（GET 只读核对面，不触发执行）
  const view = unwrap(await (await request.get(mom(`/cases/${id}`))).json());
  expect(view.stage).toBe('VERIFYING');
  expect(Object.keys(view.actions ?? {}).length).toBeGreaterThan(0);
  // 桌面同步：该案例离开待批准，事项行显示核验中
  await page.getByTestId('ops-entry-desk').click();
  await expect(page.getByTestId('ops-strip')).toBeVisible();
  await expect(strip(page)).toContainText('待批准 0');
  await expect(rows(page).filter({ hasText: id }).first()).toContainText('核验中');
});

// INTENT-027（Issue #340）：执行受阻时批准保留，批准到期后卡片明确提示重新批准。
// 注：证据快照 TTL 与批准 TTL 同为 5 分钟，过期后按现行补救路径先 refresh_plan 再批准。
test('E2E-OPSEXPIRE: 执行受阻的批准到期后卡片提示已过期，刷新方案后可重新批准', async ({ page, request }) => {
  const id = await scenario(request);
  // 测试布置：注入资源故障，让执行前提不满足（批准校验不查资源可用性）
  await command(request, id, { command: 'fault', key: 'resources_available', value: false });
  await openDesk(page);
  const row = rows(page).filter({ hasText: id }).first();
  await row.getByRole('button', { name: '在频道中处理' }).click();
  const card = page.getByTestId('ops-card').filter({ hasText: id });
  await expect(card).toBeVisible();
  await card.getByRole('button', { name: /^批准（方案修订/ }).click();
  // 批准保留、执行受阻：卡片显示已批准待执行与受阻原因，引擎无动作
  await expect(card).toContainText('已批准');
  await expect(card).toContainText('执行受阻');
  const view = unwrap(await (await request.get(mom(`/cases/${id}`))).json());
  expect(view.stage).toBe('WAITING_HUMAN');
  expect(JSON.stringify(view.decision_inbox)).toContain('supervisor');
  expect(Object.keys(view.actions ?? {})).toHaveLength(0);
  const firstExpiry = view.decision_inbox[0].approved.production.expires_at;
  // 推进引擎时间越过批准有效期（TTL 5 分钟），不调用任何执行接口
  await command(request, id, { command: 'advance', minutes: 10 });
  // 卡片明确提示批准已过期，需重新批准；重新批准入口可见
  await expect(card).toContainText('批准已过期');
  await expect(card).toContainText('需重新批准');
  await expect(card.getByRole('button', { name: '重新批准' })).toBeVisible();
  // 恢复资源并刷新方案（现行补救路径，非执行入口）：方案重评为可行，回到待批准（plan_revision+1）
  await command(request, id, { command: 'fault', key: 'resources_available', value: true });
  await command(request, id, { command: 'refresh_plan' });
  await command(request, id, { command: 'advance', minutes: 3 });
  await expect(card).toContainText('待批准');
  // 刷新后在卡上重新批准：批准即执行成功，卡片显示核验中，新批准有效期刷新
  await card.getByRole('button', { name: /^批准（方案修订/ }).click();
  await expect(card).toContainText('核验中');
  const view2 = unwrap(await (await request.get(mom(`/cases/${id}`))).json());
  expect(view2.stage).toBe('VERIFYING');
  const renewed = view2.decision_inbox[0].approved.production;
  expect(renewed.approver).toBe('supervisor');
  expect(renewed.expires_at).toBeGreaterThan(firstExpiry);
  expect(Object.keys(view2.actions ?? {}).length).toBeGreaterThan(0);
});

test('E2E-ADREAD: 运营频道阅读锚点离开后恢复', async ({ page, request }) => {
  test.setTimeout(120_000);
  await page.addInitScript(() => {
    const style = document.createElement('style');
    style.dataset.adread = '1';
    style.textContent = '.messages .msg { min-height: 280px !important; }';
    document.documentElement.appendChild(style);
  });

  const ids: string[] = [];
  for (let i = 0; i < 5; i++) ids.push(await scenario(request));
  await expect.poll(async () => (await channelMessages(request)).length, { timeout: 45_000 }).toBeGreaterThanOrEqual(5);

  await openChannel(page);
  await expect(page.getByTestId('chat-messages')).toBeVisible({ timeout: 15_000 });
  await expect(page.getByTestId('ops-card').first()).toBeVisible();
  // A2.1 恢复用 smooth scrollIntoView；等入场动画结束（scrollTop 稳定）再测锚点写入，
  // 否则恢复动画与测试赋值竞争，锚点被写到恢复位置（Q-T87/#333 签名）
  await page.waitForFunction(() => {
    const el = document.querySelector('[data-testid="chat-messages"]') as HTMLElement | null;
    if (!el) return false;
    const w = window as unknown as { __adreadPrev?: number };
    if (w.__adreadPrev === el.scrollTop) return true;
    w.__adreadPrev = el.scrollTop;
    return false;
  }, undefined, { timeout: 15_000, polling: 250 });
  // T-100：ops 服务器无桌面 fixture 任务；回首页前播种 home 快照卡（与 desktop.spec 的 beforeEach reset 等价）
  const fr = await request.post(on + '/api/desktop/v1/snapshot/fixture/reset');
  expect(fr.ok()).toBeTruthy();

  const targetId = ids[2];
  const targetCard = page.getByTestId('ops-card').filter({ hasText: targetId }).first();
  await expect(targetCard).toBeVisible();
  const messageId = await targetCard.evaluate((el) => el.closest('[data-message-id]')?.getAttribute('data-message-id'));
  expect(messageId).toBeTruthy();
  // 把目标卡滚进视口（内容高度不足以将其置顶时钳到底部——产品锚点如实记录
  // 「当前首条可见消息」，期望值按同一规则在页内计算，不假设可达位置）
  const expectedAnchor = await page.getByTestId('chat-messages').evaluate((root, mid) => {
    const box = root as HTMLElement;
    const msg = box.querySelector(`[data-message-id="${mid}"]`) as HTMLElement | null;
    if (!msg) throw new Error('missing message');
    box.scrollTop = Math.min(
      msg.getBoundingClientRect().top - box.getBoundingClientRect().top + box.scrollTop,
      box.scrollHeight - box.clientHeight,
    );
    const rootTop = box.getBoundingClientRect().top;
    for (const el of Array.from(box.querySelectorAll<HTMLElement>('[data-message-id]'))) {
      const rel = el.getBoundingClientRect().top - rootTop + box.scrollTop;
      if (rel + el.offsetHeight > box.scrollTop + 1) return el.getAttribute('data-message-id');
    }
    return null;
  }, messageId as string);
  await page.waitForTimeout(200);
  // 锚点语义（DESIGN §3）：记录滚动停止时视口顶可见的首条消息及其偏移。
  // 目标卡可能超出最大滚动（钳制），此时锚点=钳制位置的首条可见消息——语义仍忠实。
  const topVisibleAfterScroll = await page.evaluate(() => {
    const root = document.querySelector('[data-testid="chat-messages"]') as HTMLElement | null;
    if (!root) return null;
    const rootTop = root.getBoundingClientRect().top;
    for (const n of Array.from(root.querySelectorAll('[data-message-id]'))) {
      const el = n as HTMLElement;
      const rel = el.getBoundingClientRect().top - rootTop + root.scrollTop;
      if (rel + el.offsetHeight > root.scrollTop + 1) return el.getAttribute('data-message-id');
    }
    return null;
  }, CHANNEL);
  expect(topVisibleAfterScroll).toBeTruthy();
  await expect
    .poll(async () =>
      page.evaluate((cid) => {
        try {
          const raw = localStorage.getItem('an.desktop.readAnchor.v1:' + cid);
          return raw ? (JSON.parse(raw) as { messageId: string }).messageId : null;
        } catch {
          return null;
        }
      }, CHANNEL),
      { timeout: 10_000 },
    )
    .toBe(topVisibleAfterScroll);

  // 软切换：避免整页刷新打乱恢复时序
  await page.getByRole('button', { name: '我的桌面', exact: true }).click();
  await expect(page.getByTestId('desktop-home')).toBeVisible();
  await page.getByRole('navigation', { name: '最近工作' }).getByRole('button', { name: /运营频道/ }).click();
  await expect(page.getByTestId('chat-messages')).toBeVisible();
  await expect
    .poll(async () =>
      page.evaluate(() => {
        const root = document.querySelector('[data-testid="chat-messages"]') as HTMLElement | null;
        if (!root) return null;
        const rootTop = root.getBoundingClientRect().top;
        for (const n of Array.from(root.querySelectorAll('[data-message-id]'))) {
          const el = n as HTMLElement;
          const rel = el.getBoundingClientRect().top - rootTop + root.scrollTop;
          if (rel + el.offsetHeight > root.scrollTop + 1) return el.getAttribute('data-message-id');
        }
        return null;
      }),
      { timeout: 10_000 },
    )
    .toBe(topVisibleAfterScroll);

  // 更深的离开路径：进仿真实验再回频道（T-88 后首页卡片改为真实任务数据源，
  // ops 实例无 SMT-03 任务卡；锚点须在更深导航往返后保持）
  await page.getByTestId('ops-entry-des').click();
  await expect(page.getByTestId('des-experiment')).toBeVisible();
  await page.getByRole('navigation', { name: '最近工作' }).getByRole('button', { name: /运营频道/ }).click();
  await expect(page.getByTestId('chat-messages')).toBeVisible();
  await expect
    .poll(async () =>
      page.evaluate(() => {
        const root = document.querySelector('[data-testid="chat-messages"]') as HTMLElement | null;
        if (!root) return null;
        const rootTop = root.getBoundingClientRect().top;
        for (const n of Array.from(root.querySelectorAll('[data-message-id]'))) {
          const el = n as HTMLElement;
          const rel = el.getBoundingClientRect().top - rootTop + root.scrollTop;
          if (rel + el.offsetHeight > root.scrollTop + 1) return el.getAttribute('data-message-id');
        }
        return null;
      }),
      { timeout: 10_000 },
    )
    .toBe(expectedAnchor);
});

test('E2E-OPSOFF: 关闭开关（默认）时没有桌面页签和运营频道，原有会话行为不变', async ({ page, request }) => {
  // 默认 harness（18787）没有配置 [mom]，chat_bridge 默认关闭；MOM 事件照常可以注入
  const r = await request.post('/mom/api/mom/scenarios/s1');
  expect(r.ok()).toBeTruthy();
  await page.goto('/');
  await expect(page.getByRole('tab', { name: /运营桌面/ })).toHaveCount(0);
  await expect(page.getByRole('complementary', { name: '会话列表' }).getByRole('button', { name: /运营频道/ })).toHaveCount(0);
  expect((await request.get('/api/mom/desk')).status()).toBe(404);
  const convs = await (await request.get('/api/conversations')).json();
  expect(convs.some((c: { id: string }) => c.id === CHANNEL)).toBe(false);
  await page.getByRole('button', { name: '＋ 新会话', exact: true }).click();
  await page.getByRole('textbox', { name: '输入消息' }).fill('你好验证');
  await page.getByRole('button', { name: '发送', exact: true }).click();
  await expect(page.locator('.msg.assistant').last()).toContainText('你好，验证成功');
});

// UX-07-I5 / UXFIX-P（#341，INTENT-2026-026）：执行回执与核验证据来自引擎（CH-P6），
// 分层显示已提交 → 源系统已受理 → 已核验并标来源；未执行时不显示“已提交”（CH-P8）。
test('E2E-OPSRECEIPT: 未执行不显示“已提交”；执行后回执分层来自引擎并标来源', async ({ page, request }) => {
  // A：批准但未执行——“查看执行”显示“尚未执行”，不出现“已提交”
  const idA = await scenario(request);
  const viewA = unwrap(await (await request.get(mom(`/cases/${idA}`))).json());
  await command(request, idA, { command: 'approve', scope: 'production', plan_revision: viewA.plan_revision, actor: 'supervisor' });
  await openChannel(page);
  const cardA = page.getByTestId('ops-card').filter({ hasText: idA }).first();
  await expect(cardA).toBeVisible();
  await cardA.getByRole('button', { name: '查看执行', exact: true }).click();
  const receiptA = cardA.getByTestId('execution-receipt');
  await expect(receiptA).toContainText('尚未执行');
  await expect(receiptA).not.toContainText('已提交');

  // B：创建并等卡发布后再批准、执行——发布器在消费积压事件时按案例“当前”阶段分级，
  // 若执行先于首个发布节拍（stage=VERIFYING）会被判 P1 而不新发卡（发布器缺陷已派
  // 第 3 线：#384）；用例确定性起见，等卡发布（2 条）后再执行。
  const idB = await scenario(request);
  await expect.poll(async () => (await channelMessages(request)).length, { timeout: 15_000 }).toBe(2);
  await page.reload();
  const cardB = page.getByTestId('ops-card').filter({ hasText: idB }).first();
  await expect(cardB).toBeVisible();
  const viewB = unwrap(await (await request.get(mom(`/cases/${idB}`))).json());
  await command(request, idB, { command: 'approve', scope: 'production', plan_revision: viewB.plan_revision, actor: 'supervisor' });
  await command(request, idB, { command: 'execute', scope: 'production' });
  await expect(cardB).toContainText('核验中', { timeout: 15_000 });
  await cardB.getByRole('button', { name: '查看执行', exact: true }).click();
  const receiptB = cardB.getByTestId('execution-receipt');
  await expect(receiptB).toContainText('已受理');
  await expect(receiptB).toContainText('mock-op:');
  await expect(receiptB).toContainText('模拟');
  await expect(receiptB).not.toContainText('受理 / 已提交'); // 写死文本必须移除

  // C：核验证据来自引擎证据表，不再写死“现场照片与点检记录”
  await command(request, idB, { command: 'advance', minutes: 5 });
  await command(request, idB, { command: 'close' });
  const evidence = cardB.getByTestId('verify-evidence');
  await expect(evidence).toBeVisible();
  await expect(evidence).not.toContainText('现场照片与点检记录');
  await expect(evidence).toContainText(/mock-field-verification|obs:|暂无核验证据/);
});

// UX-07-I6 / UXFIX-Q（#342，INTENT-2026-028/029）：批准前看得到方案要点，约束与阶段用中文，
// 批准按钮写明方案修订，批准后阶段显示“已批准，待执行”；卡片与工作台不出现英文状态码。
test('E2E-OPSPLAN: 方案要点可见、约束中文可折叠、批准后阶段中文', async ({ page, request }) => {
  const id = await scenario(request);
  await openChannel(page);
  const card = page.getByTestId('ops-card').filter({ hasText: id }).first();
  await expect(card).toBeVisible();

  // 批准前：查看方案显示要点（做什么 / 影响 / 关键参数 / 来源与版本）
  await card.getByRole('button', { name: '查看方案', exact: true }).click();
  const plan = card.getByTestId('ops-plan-points');
  await expect(plan).toBeVisible();
  await expect(plan).toContainText('方案修订 1');
  await expect(plan).toContainText(/产量|产能/);
  await expect(plan).toContainText('其他订单影响');

  // 约束用中文、原文可折叠（默认不展示英文原文，展开后可见）
  await expect(card).toContainText('不得绕过安全联锁或质量放行');
  const original = card.getByText('Never bypass safety interlock').first();
  await expect(original).not.toBeVisible();
  await card.getByText('约束原文（英文）').click();
  await expect(original).toBeVisible();

  // 批准按钮写明批准的是哪个方案修订
  await expect(card.getByRole('button', { name: /批准（方案修订 1）/ })).toBeVisible();

  // 批准后：阶段不再显示“待批准”——MOM 模拟卡批准即执行（#376），
  // 依次为“已批准，待执行”或执行状态（核验中 / 已关闭）
  await card.getByRole('button', { name: /批准（方案修订 1）/ }).click();
  await expect(card.getByTestId('ops-stage')).not.toContainText('待批准', { timeout: 15_000 });
  await expect(card.getByTestId('ops-stage')).toContainText(/已批准，待执行|核验中|已关闭/);

  // 工作台不出现英文状态码
  await page.getByTestId('ops-entry-workbench').click();
  await expect(page.getByTestId('mom-workbench')).toBeVisible();
  await expect(page.getByTestId('mom-workbench')).not.toContainText(/WAITING_HUMAN|INVESTIGATING|BLOCKED/);
});
