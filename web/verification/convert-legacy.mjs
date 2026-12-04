// 一次性把 features.json + CASES.md 拆成两个目录。转换前后对不上就退出，不改文件。
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import {
  caseIdForTest,
  convertLegacy,
  parityIssues,
  rustCaseKinds,
} from './registry.mjs';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const featuresPath = path.join(root, 'docs/testing/features.json');
const casesPath = path.join(root, 'docs/testing/CASES.md');

if (!existsSync(featuresPath)) {
  console.log('features.json 已不在，跳过转换。');
  process.exit(0);
}

const features = JSON.parse(readFileSync(featuresPath, 'utf8'));
const casesMd = readFileSync(casesPath, 'utf8');

function orphanFeature(id) {
  if (id.startsWith('PY-DLP')) return 'tools-evals';
  if (id.startsWith('P-MOM')) return 'mom-workbench-prototype';
  return null;
}

const draft = convertLegacy(features, casesMd, { orphanFeature, kindOf: () => 'integration' });
const whereByCase = new Map();
for (const hit of rustCaseKinds(root)) {
  const id = caseIdForTest(hit.fn, draft.caseDocs.map((c) => c.id));
  if (!id) continue;
  const bag = whereByCase.get(id) ?? new Set();
  bag.add(hit.where);
  whereByCase.set(id, bag);
}

function kindOf(id) {
  if (id.startsWith('E2E-') || id.startsWith('P-')) return 'browser-e2e';
  if (id.startsWith('PY-')) return 'unit';
  if (id.startsWith('HTTP-')) return 'integration';
  const wheres = whereByCase.get(id);
  if (wheres?.has('simulation')) return 'simulation';
  if (wheres && [...wheres].every((w) => w === 'unit')) return 'unit';
  return 'integration';
}

const converted = convertLegacy(features, casesMd, { orphanFeature, kindOf });
const issues = parityIssues(features, casesMd, converted);
if (converted.errors.length || issues.length) {
  console.error(converted.errors.concat(issues).join('\n'));
  process.exit(1);
}

const unsafe = converted.caseDocs.filter((c) => !/^[A-Za-z0-9][A-Za-z0-9._-]*$/.test(c.id));
if (unsafe.length) {
  console.error(`unsafe case id: ${unsafe.map((c) => c.id).join(', ')}`);
  process.exit(1);
}

const featureDir = path.join(root, 'docs/testing/features');
const caseDir = path.join(root, 'docs/testing/cases');
mkdirSync(featureDir, { recursive: true });
mkdirSync(caseDir, { recursive: true });
for (const feature of converted.featureDocs) {
  writeFileSync(path.join(featureDir, `${feature.id}.yaml`), `${JSON.stringify(feature, null, 2)}\n`);
}
for (const item of converted.caseDocs) {
  writeFileSync(path.join(caseDir, `${item.id}.yaml`), `${JSON.stringify(item, null, 2)}\n`);
}

const counts = {};
for (const item of converted.caseDocs) counts[item.kind] = (counts[item.kind] ?? 0) + 1;
console.log(`wrote ${converted.featureDocs.length} features, ${converted.caseDocs.length} cases`);
console.log(JSON.stringify(counts));

if (process.argv.includes('--replace-legacy')) {
  rmSync(featuresPath);
  writeFileSync(casesPath, `${pointer()}\n`);
  console.log('removed features.json and replaced CASES.md with the pointer page');
}

function pointer() {
  return `# 验收用例

一个用例一个文件，目录是 [\`cases/\`](cases/)。特性元信息在 [\`features/\`](features/)，一个特性一个文件。特性的用例清单不在特性文件里重复，由用例文件的 \`feature\` 字段推导。

新增用例：在 \`docs/testing/cases/\` 加 \`<用例编号>.yaml\`（文件名与 \`id\` 相同）。字段见 [CASE_REGISTRY.md](CASE_REGISTRY.md)。

给人看的汇总表不入库。在仓库根执行：

\`\`\`bash
node web/verification/build-registry.mjs
\`\`\`

产物在 \`web/test-results/features.json\` 和 \`web/test-results/CASES.md\`（已 gitignore）。\`npm run test:map\` 会生成它们，CI 把这两份文件当作产物上传。

在途 PR 还在改旧的 \`features.json\` / \`CASES.md\` 时，合并 master 后执行：

\`\`\`bash
node web/verification/migrate-pr-cases.mjs
\`\`\`
`;
}
