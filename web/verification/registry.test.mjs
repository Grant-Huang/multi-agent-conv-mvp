// 用例登记：文件名与编号一致、特性必须存在、编号全仓唯一；转换前后核对。
import test from 'node:test';
import assert from 'node:assert/strict';
import {
  validateRegistry,
  assembleFeatures,
  convertLegacy,
  parityIssues,
  splitRow,
  migrationPlan,
} from './registry.mjs';

const feature = (id) => ({ id, document: `${id}.md`, sources: ['src/a.rs'], coverage: 'backend' });

test('文件名与用例编号不一致时报错', () => {
  const errors = validateRegistry(
    [feature('chat')],
    [{ id: 'E2E-CHAT', file: 'E2E-OTHER.yaml', feature: 'chat', map: 'browser', kind: 'browser-e2e' }],
  );
  assert.ok(errors.some((e) => e.includes('E2E-OTHER.yaml') && e.includes('E2E-CHAT')));
});

test('特性文件名与特性编号不一致时报错', () => {
  const errors = validateRegistry(
    [{ ...feature('chat'), file: 'other.yaml' }],
    [],
  );
  assert.ok(errors.some((e) => e.includes('other.yaml')));
});

test('用例指向不存在的特性时报错', () => {
  const errors = validateRegistry(
    [feature('chat')],
    [{ id: 'RT-CHAT-01', file: 'RT-CHAT-01.yaml', feature: 'missing', map: 'runtime', kind: 'integration' }],
  );
  assert.ok(errors.some((e) => e.includes('RT-CHAT-01') && e.includes('missing')));
});

test('用例编号重复时报错', () => {
  const one = { id: 'E2E-CHAT', file: 'E2E-CHAT.yaml', feature: 'chat', map: 'browser', kind: 'browser-e2e' };
  const errors = validateRegistry([feature('chat')], [one, { ...one }]);
  assert.ok(errors.some((e) => e.includes('duplicate') && e.includes('E2E-CHAT')));
});

test('登记合法时不报错', () => {
  const errors = validateRegistry(
    [feature('chat')],
    [{ id: 'E2E-CHAT', file: 'E2E-CHAT.yaml', feature: 'chat', map: 'browser', kind: 'browser-e2e' }],
  );
  assert.deepEqual(errors, []);
});

test('特性的用例清单由用例文件推导，未入图的用例不进入清单', () => {
  const features = [feature('chat'), feature('approval')];
  const cases = [
    { id: 'E2E-ONE', feature: 'chat', map: 'browser', map_ord: { chat: 1 }, kind: 'browser-e2e' },
    { id: 'E2E-TWO', feature: ['chat', 'approval'], map: 'browser', map_ord: { chat: 0, approval: 0 }, kind: 'browser-e2e' },
    { id: 'RT-ONE', feature: 'chat', map: 'runtime', map_ord: { chat: 0 }, kind: 'integration' },
    { id: 'PY-DLP-M2', feature: 'chat', map: 'none', kind: 'unit' },
  ];
  const assembled = assembleFeatures(features, cases);
  const chat = assembled.find((f) => f.id === 'chat');
  const approval = assembled.find((f) => f.id === 'approval');
  assert.deepEqual(chat.cases, ['E2E-TWO', 'E2E-ONE']);
  assert.deepEqual(approval.cases, ['E2E-TWO']);
  assert.deepEqual(chat.runtime_cases, ['RT-ONE']);
  assert.equal(approval.runtime_cases, undefined);
});

const legacyFeatures = [
  {
    id: 'chat',
    document: 'docs/chat.md',
    sources: ['web/src/a.ts'],
    coverage: 'browser',
    cases: ['E2E-HI', 'E2E-BOTH'],
    runtime_cases: ['RT-HI-01'],
    note: '保留',
  },
  {
    id: 'approval',
    document: 'docs/approval.md',
    sources: ['web/src/b.ts'],
    coverage: 'browser',
    cases: ['E2E-BOTH'],
  },
];

const legacyCases = `# 样例

说明文字不进入用例。

## 问候

| Case | Feature | Given | When | Then |
|---|---|---|---|---|
| E2E-HI | navigation | 已登录 | 打招呼 | 有回复 |
| E2E-BOTH | chat / approval | 待批 | 批准 | 已执行 |

## 运行时

| Case | Feature | Given / When | Then |
|---|---|---|---|
| RT-HI-01 | chat | 调用接口 | 返回 200 |
| RT-HI-02 | chat | 带 judge || route 的句子 | 再探测 | 两列都保留 |

## 不进登记表

| Case | Given | When | Then |
|---|---|---|---|
| PY-DLP-M2 | 含凭证 | evaluate | BLOCK |
`;

test('转换前后用例数、特性集合和列文字一致', () => {
  const converted = convertLegacy(legacyFeatures, legacyCases, {
    orphanFeature: (id) => (id.startsWith('PY-') ? 'chat' : null),
    kindOf: (id) => (id.startsWith('E2E-') ? 'browser-e2e' : id.startsWith('PY-') ? 'unit' : 'integration'),
  });
  assert.deepEqual(converted.errors, []);
  const issues = parityIssues(legacyFeatures, legacyCases, converted);
  assert.deepEqual(issues, []);
  const both = converted.caseDocs.find((c) => c.id === 'E2E-BOTH');
  assert.deepEqual(both.feature, ['chat', 'approval']);
  assert.equal(both.cells[1], 'chat / approval');
  const hi = converted.caseDocs.find((c) => c.id === 'E2E-HI');
  assert.equal(hi.feature, 'chat');
  assert.equal(hi.cells[1], 'navigation');
  const wide = converted.caseDocs.find((c) => c.id === 'RT-HI-02');
  assert.deepEqual(wide.cells.slice(2), ['带 judge || route 的句子', '再探测', '两列都保留']);
  assert.equal(wide.map, 'none');
  const py = converted.caseDocs.find((c) => c.id === 'PY-DLP-M2');
  assert.equal(py.feature, 'chat');
  assert.equal(py.map, 'none');
  const chat = converted.featureDocs.find((f) => f.id === 'chat');
  assert.equal(chat.note, '保留');
  assert.equal(chat.cases, undefined);
  assert.equal(chat.runtime_cases, undefined);
});

test('单元格里的竖线不切开列，缺空格的分隔仍切开', () => {
  assert.deepEqual(
    splitRow('| RT-ADACL-01 | ai-desktop | 读 `view=summary|source` | **200** |'),
    ['RT-ADACL-01', 'ai-desktop', '读 `view=summary|source`', '**200**'],
  );
  assert.deepEqual(
    splitRow('| RT-AGCHAT-10 | agent-chat | 名字（例如 `cursor`）| 助手名为空 |'),
    ['RT-AGCHAT-10', 'agent-chat', '名字（例如 `cursor`）', '助手名为空'],
  );
});

test('迁移只写出相对基线有变化的用例和特性', () => {
  const plan = migrationPlan({
    baseFeatures: legacyFeatures,
    headFeatures: [
      ...legacyFeatures.slice(0, 1).map((f) => ({ ...f, cases: [...f.cases, 'E2E-NEW'] })),
      legacyFeatures[1],
    ],
    baseMd: legacyCases,
    headMd: `${legacyCases}| E2E-NEW | chat | 新 | 做 | 成 |\n`,
    kindOf: (id) => (id.startsWith('E2E-') ? 'browser-e2e' : 'integration'),
    orphanFeature: (id) => (id.startsWith('PY-') ? 'chat' : null),
  });
  assert.deepEqual(plan.errors, []);
  assert.deepEqual(plan.caseWrites.map((c) => c.id), ['E2E-NEW']);
  assert.deepEqual(plan.caseDeletes, []);
  assert.deepEqual(plan.featureWrites.map((f) => f.id), []);
});
