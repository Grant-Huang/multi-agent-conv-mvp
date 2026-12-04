// 从 docs/testing/features 与 cases 生成汇总，写到 web/test-results/（不入库）。
import { mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { assembleFeatures, loadRegistry, renderCasesMarkdown, validateRegistry } from './registry.mjs';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const { features, cases } = loadRegistry(root);
const errors = validateRegistry(features, cases);
if (errors.length) {
  console.error(errors.join('\n'));
  process.exit(1);
}
const assembled = assembleFeatures(features, cases);
const outDir = path.join(root, 'web/test-results');
mkdirSync(outDir, { recursive: true });
writeFileSync(path.join(outDir, 'features.json'), `${JSON.stringify(assembled, null, 2)}\n`);
writeFileSync(path.join(outDir, 'CASES.md'), renderCasesMarkdown(cases));
console.log(`registry built: ${assembled.length} features, ${cases.length} cases → web/test-results/`);
