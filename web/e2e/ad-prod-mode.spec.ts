import { test, expect, type APIRequestContext } from '@playwright/test';
import { spawn } from 'node:child_process';
import { mkdtemp, mkdir, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

// UXFIX-B（#305，INTENT-003，CH-U5）：测试模式关闭（服务端 desktop.test_fixtures=false）
// 时，服务端在快照里告知 false，正常界面的测试控件数量为 0（本用例覆盖设置面板的
// “注入冲突（测试）”；工作区模拟按钮与证据面板身份切换由 WorkspaceView/EvidencePanel
// 的组件级测试覆盖——生产模式无夹具任务，无法经界面打开工作区）。
// 开启时现有 E2E（desktop.spec.ts 等）不变。与 ops.spec.ts 同样的自管服务器方式
//（端口 18795，不复用 harness）。

const port = 18795;
const on = `http://127.0.0.1:${port}`;
const root = fileURLToPath(new URL('../../', import.meta.url));

let child: ReturnType<typeof spawn> | undefined;
let logs = '';

async function startProdServer(): Promise<void> {
  const dir = await mkdtemp(path.join(tmpdir(), 'an-prod-mode-'));
  await mkdir(path.join(dir, 'workspace'), { recursive: true });
  await mkdir(path.join(dir, 'logs'), { recursive: true });
  const config = path.join(dir, 'config.toml');
  // 无 [desktop] 段：test_fixtures 缺省 false（生产形态）；快照应告知 false
  await writeFile(config, [
    '[server]', `bind="127.0.0.1:${port}"`, `db_path=${JSON.stringify(path.join(dir, 'app.db'))}`,
    `static_dir=${JSON.stringify(path.join(root, 'web/dist'))}`,
    '[llm]', 'base_url="http://127.0.0.1:1/v1"', 'model="unused"', 'max_retries=0', 'timeout_secs=2',
    '[agents.general]', `workspace_dir=${JSON.stringify(path.join(dir, 'workspace'))}`, 'websearch_command=""',
    '[agents.coding]', 'enabled=false',
    '[acp]', 'auto_detect=false',
    '[nodes]', 'discovery=false',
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
}

test.beforeEach(async () => { await startProdServer(); });
test.afterEach(async () => { await stopServer(); });

const getJson = async (request: APIRequestContext, p: string) => (await (await request.get(`${on}${p}`)).json()) as unknown;

test('E2E-ADTESTCTRL: 测试模式关闭时快照告知 false 且设置面板无测试控件', async ({ page, request }) => {
  // 服务端告知：快照 test_fixtures=false（UXFIX-B 的服务端口径）
  const snap = (await getJson(request, '/api/desktop/v1/snapshot')) as { test_fixtures?: boolean };
  expect(snap.test_fixtures).toBe(false);

  // 打开「设置与管理」→ 助理：无“注入冲突（测试）”
  await page.goto(on + '/');
  await page.getByTestId('open-settings').click();
  await expect(page.getByTestId('settings-panel')).toBeVisible();
  await expect(page.getByTestId('profile-inject-conflict')).toHaveCount(0);
  await expect(page.getByTestId('settings-panel')).not.toContainText('注入冲突（测试）');
});

// #596 U-02（界面减法）：正式配置下没有夹具任务，左栏「最近」不得写死 SMT-03 入口。
test('E2E-NOFAKE-NAV: 正式配置下左栏不出现写死的 SMT-03 / TASK-2026-018', async ({ page }) => {
  await page.goto(on + '/');
  await expect(page.getByRole('complementary', { name: '会话列表' })).toBeVisible();
  const nav = page.getByRole('navigation', { name: '最近工作' });
  await expect(nav).not.toContainText('SMT-03');
  await expect(nav).not.toContainText('TASK-2026-018');
  await expect(page.locator('body')).not.toContainText('TASK-2026-018');
});

// #596 验收条件 2：正式配置（test_fixtures=false）下，用户能看到的页面文字里不得出现开发用词与夹具数据。
const FORBIDDEN: Array<[string, RegExp]> = [
  ['模拟', /模拟/], ['Mock', /mock/i], ['O-Agent', /O-Agent/], ['A2', /\bA2\b/], ['S2', /\bS2\b/], ['S3', /\bS3\b/],
  ['json_schema', /json_schema/], ['ACP', /\bACP\b/], ['AgentNexus', /AgentNexus/],
  ['TASK-2026-018', /TASK-2026-018/],
  // 「产线联锁」是编造的助理消息种子；U-01（#630）已让正式配置不再写入，这里守住不回潮。
  ['产线联锁', /产线联锁/],
];

test('E2E-NOFAKE-WORDS: 正式配置下各主要页面不出现开发用词与夹具数据', async ({ page }) => {
  const hits: string[] = [];
  // 抓取当前页面可见文字（含 aria-label / title 等用户可读属性），登记命中的禁用词
  const scan = async (where: string) => {
    const text = await page.evaluate(() => {
      const parts: string[] = [document.title, document.body.innerText];
      document.querySelectorAll('[aria-label],[title],[placeholder]').forEach(e => {
        for (const a of ['aria-label', 'title', 'placeholder']) { const v = e.getAttribute(a); if (v) parts.push(v); }
      });
      return parts.join('\n');
    });
    for (const [name, re] of FORBIDDEN) if (re.test(text)) hits.push(`${where}: ${name}`);
  };

  await page.goto(on + '/');
  await expect(page.getByTestId('desktop-home')).toBeVisible();
  await scan('首页');

  await page.getByTestId('open-tasks').click();
  await expect(page.getByTestId('tasks-side')).toBeVisible();
  await scan('任务侧栏');

  await page.getByTestId('open-history').click();
  await expect(page.getByTestId('history-panel')).toBeVisible();
  await scan('历史侧栏');

  await page.getByTestId('open-settings').click();
  await expect(page.getByTestId('settings-panel')).toBeVisible();
  await scan('设置');
  for (const id of ['assistant', 'connect']) {
    await page.getByTestId(`settings-cat-${id}`).click();
    await scan(`设置/${id}`);
    await page.keyboard.press('Escape');
  }

  await page.getByTestId('ops-entry-des').click();
  await scan('仿真实验');

  expect(hits, '正式配置下出现了开发用词或夹具数据').toEqual([]);
});

// #596 U-01：正式配置下助理消息为空，首页任何位置都不得出现编造的「产线联锁」提醒。
test('E2E-NOFAKE-ASSIST: 正式配置下首页不出现编造的「产线联锁」助理消息', async ({ page, request }) => {
  const msgs = (await getJson(request, '/api/desktop/v1/assistant/messages')) as { items: unknown[]; unread_count: number };
  expect(msgs.items).toHaveLength(0);
  expect(msgs.unread_count).toBe(0);
  await page.goto(on + '/');
  await expect(page.getByRole('complementary', { name: '会话列表' })).toBeVisible();
  await expect(page.locator('body')).not.toContainText('产线联锁');
});

// #596 U-01 补充（#608）：正式配置下证据读接口不得惰性写入 SMT-03 种子与 alice/carol 授权。
test('E2E-NOFAKE-EVID: 正式配置下证据搜索为空，首页不出现 SMT-03', async ({ page, request }) => {
  const res = (await getJson(request, '/api/desktop/v1/evidence/search?q=')) as { evidence: unknown[] };
  expect(res.evidence).toHaveLength(0);
  await page.goto(on + '/');
  await expect(page.getByRole('complementary', { name: '会话列表' })).toBeVisible();
  await expect(page.locator('body')).not.toContainText('SMT-03');
});

// #596 U-21：首页三栏没有数据时各给一句引导；“Agent 工作”改成用户能懂的名字。
test('E2E-HOMEEMPTY: 正式配置下首页空栏有引导，栏名用户能懂', async ({ page }) => {
  await page.goto(on + '/');
  await expect(page.getByTestId('desktop-home')).toBeVisible();
  for (const name of ['我的工作', '交给助理的工作', '为你关注']) {
    const zone = page.getByRole('region', { name, exact: true });
    await expect(zone).toBeVisible();
    // 没有卡片时，除了标题还要有一句引导
    await expect(zone.getByTestId('zone-empty')).toBeVisible();
  }
  await expect(page.getByText('Agent 工作', { exact: true })).toHaveCount(0);
});

// #673 验收 1：连接页的「添加自定义助手」表单点开后，说明文字里也不得出现开发用词「ACP」。
test('E2E-NOFAKE-CUSTOMFORM: 正式配置下展开「添加自定义助手」后不出现 ACP', async ({ page }) => {
  await page.goto(on + '/');
  await expect(page.getByTestId('desktop-home')).toBeVisible();
  await page.getByTestId('open-settings').click();
  await expect(page.getByTestId('settings-panel')).toBeVisible();
  await page.getByTestId('settings-cat-connect').click();
  await page.getByRole('button', { name: '添加自定义助手' }).click();
  const form = page.getByRole('form', { name: '添加自定义助手' });
  await expect(form).toBeVisible();
  // 与 NOFAKE-WORDS 同样的口径：可见文字 + title / aria-label / placeholder
  const text = await page.evaluate(() => {
    const parts: string[] = [document.body.innerText];
    document.querySelectorAll('[aria-label],[title],[placeholder]').forEach(e => {
      for (const a of ['aria-label', 'title', 'placeholder']) { const v = e.getAttribute(a); if (v) parts.push(v); }
    });
    return parts.join('\n');
  });
  expect(text, '展开自定义助手表单后出现了开发用词 ACP').not.toMatch(/\bACP\b/);
});
