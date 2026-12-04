// 把在途分支对旧 features.json / CASES.md 的改动写成一用例一文件。
// 在合并 master（旧文件已删除或冲突）之前，于本分支执行。
import { execFileSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { migrationPlan } from './registry.mjs';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');

function gitShow(rev, file) {
  try {
    return execFileSync('git', ['show', `${rev}:${file}`], { cwd: root, encoding: 'utf8' });
  } catch {
    return null;
  }
}

function gitOk(args) {
  try {
    return execFileSync('git', args, { cwd: root, encoding: 'utf8' });
  } catch {
    return null;
  }
}

function resolveBase() {
  const arg = process.argv.find((a) => a.startsWith('--base='));
  if (arg) return arg.slice('--base='.length);
  if (gitShow('origin/master', 'docs/testing/features.json') != null) return 'origin/master';
  const deleted = gitOk(['log', '-1', '--diff-filter=D', '--format=%H', 'origin/master', '--', 'docs/testing/features.json']);
  if (deleted?.trim()) return `${deleted.trim()}^`;
  return 'origin/master';
}

function readHead(file) {
  const full = path.join(root, file);
  if (existsSync(full)) {
    const text = readFileSync(full, 'utf8');
    if (!text.includes('<<<<<<<')) return text;
  }
  // 合并冲突时用本分支一侧（stage 2）。
  return gitOk(['show', `:2:${file}`]);
}

const base = resolveBase();
const baseFeaturesText = gitShow(base, 'docs/testing/features.json');
const baseCases = gitShow(base, 'docs/testing/CASES.md');
const headFeaturesText = readHead('docs/testing/features.json');
const headCases = readHead('docs/testing/CASES.md');

if (!baseFeaturesText || !baseCases) {
  console.error(`基线 ${base} 上已经没有旧的 features.json / CASES.md。请把本分支里新增的用例直接写成 docs/testing/cases/<编号>.yaml。`);
  process.exit(1);
}
if (!headFeaturesText || !headCases) {
  console.error('工作区里没有旧的 docs/testing/features.json 或 CASES.md，没有可迁移的旧格式改动。');
  process.exit(1);
}
if (headFeaturesText.includes('<<<<<<<') || headCases.includes('<<<<<<<')) {
  console.error('拿到的仍是带冲突标记的旧文件。请先 `git checkout --ours` 这两个文件，或确认 stage 2 里是本分支的版本。');
  process.exit(1);
}

function orphanFeature(id) {
  if (id.startsWith('PY-DLP')) return 'tools-evals';
  if (id.startsWith('P-MOM')) return 'mom-workbench-prototype';
  return null;
}
function kindOf(id) {
  if (id.startsWith('E2E-') || id.startsWith('P-')) return 'browser-e2e';
  if (id.startsWith('PY-')) return 'unit';
  if (id.startsWith('HTTP-')) return 'integration';
  return 'integration';
}

const plan = migrationPlan({
  baseFeatures: JSON.parse(baseFeaturesText),
  headFeatures: JSON.parse(headFeaturesText),
  baseMd: baseCases,
  headMd: headCases,
  kindOf,
  orphanFeature,
});
if (plan.errors.length) {
  console.error(plan.errors.join('\n'));
  process.exit(1);
}

const featureDir = path.join(root, 'docs/testing/features');
const caseDir = path.join(root, 'docs/testing/cases');
mkdirSync(featureDir, { recursive: true });
mkdirSync(caseDir, { recursive: true });
for (const feature of plan.featureWrites) {
  writeFileSync(path.join(featureDir, `${feature.id}.yaml`), `${JSON.stringify(feature, null, 2)}\n`);
}
for (const item of plan.caseWrites) {
  writeFileSync(path.join(caseDir, `${item.id}.yaml`), `${JSON.stringify(item, null, 2)}\n`);
}
for (const id of plan.featureDeletes) rmSync(path.join(featureDir, `${id}.yaml`), { force: true });
for (const id of plan.caseDeletes) rmSync(path.join(caseDir, `${id}.yaml`), { force: true });

console.log(`迁移完成：写 ${plan.caseWrites.length} 个用例、${plan.featureWrites.length} 个特性；删除 ${plan.caseDeletes.length} 个用例、${plan.featureDeletes.length} 个特性。`);
console.log('下一步：不要再提交旧的 features.json。CASES.md 用 master 上的说明页（git checkout origin/master -- docs/testing/CASES.md）。然后跑 npm run test:map。');
