// 用例登记：docs/testing/features/<特性>.yaml 与 docs/testing/cases/<用例>.yaml。
// 设计见 docs/testing/CASE_REGISTRY.md。文件内容是 YAML 1.2 的 JSON 子集，用 JSON.parse 读取。
import { existsSync, readdirSync, readFileSync, statSync } from 'node:fs';
import path from 'node:path';

export const CASE_MAPS = ['browser', 'runtime', 'none'];
export const CASE_KINDS = [
  'static',
  'unit',
  'integration',
  'simulation',
  'browser-e2e',
  'long-running',
  'security',
];

function stem(file) {
  return path.basename(file).replace(/\.yaml$/i, '');
}

function featureIdsOf(feature) {
  if (Array.isArray(feature)) return feature;
  if (feature === undefined || feature === null || feature === '') return [];
  return [feature];
}

// 列分隔是两侧至少有一侧空白、且不属于 `||` 的竖线。
// `summary|source` 与 `judge || route` 留在单元格里。
export function splitRow(line) {
  let s = line.trim();
  if (s.startsWith('|')) s = s.slice(1);
  if (s.endsWith('|')) s = s.slice(0, -1);
  const cells = [];
  let buf = '';
  for (let i = 0; i < s.length; i++) {
    if (s[i] === '|') {
      if (s[i - 1] === '|' || s[i + 1] === '|') {
        buf += '|';
        continue;
      }
      const prevWs = i === 0 || /\s/.test(s[i - 1]);
      const nextWs = i === s.length - 1 || /\s/.test(s[i + 1]);
      if (prevWs || nextWs) {
        cells.push(buf.trim());
        buf = '';
        continue;
      }
    }
    buf += s[i];
  }
  cells.push(buf.trim());
  return cells;
}

export function parseCasesMarkdown(text) {
  const lines = String(text).split(/\r?\n/);
  let group = '';
  let header = null;
  const rows = [];
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i];
    if (line.startsWith('#')) {
      group = line.replace(/^#+\s*/, '').trim();
      continue;
    }
    if (/^\|[-:| ]+\|$/.test(line.trim())) continue;
    if (!line.startsWith('|')) continue;
    const cells = splitRow(line);
    if (cells[0] === 'Case' || cells[0] === 'Case ID') {
      header = cells;
      continue;
    }
    rows.push({ line: i + 1, group, header: header ? [...header] : [], cells, raw: line });
  }
  return rows;
}

function featureCell(header, cells) {
  if (!header) return null;
  const idx = header.findIndex((h) => h === 'Feature' || h === '特性');
  if (idx < 0 || idx >= cells.length) return null;
  return cells[idx];
}

export function validateRegistry(features, cases) {
  const errors = [];
  const featureIds = new Set();
  for (const f of features) {
    if (!f?.id || featureIds.has(f.id)) errors.push(`duplicate or empty feature: ${f?.id}`);
    else featureIds.add(f.id);
    if (f?.file && stem(f.file) !== f.id) {
      errors.push(`${f.file}: filename must equal feature id ${f.id}`);
    }
  }
  const seen = new Set();
  for (const c of cases) {
    if (c?.file && stem(c.file) !== c.id) {
      errors.push(`${c.file}: filename must equal id ${c.id}`);
    }
    if (!c?.id || seen.has(c.id)) errors.push(`duplicate or empty case: ${c?.id}`);
    else seen.add(c.id);
    const ids = featureIdsOf(c?.feature);
    if (!ids.length) errors.push(`${c?.id}: feature must exist`);
    for (const id of ids) {
      if (!featureIds.has(id)) errors.push(`${c?.id}: feature must exist (${id})`);
    }
    if (c?.map !== undefined && !CASE_MAPS.includes(c.map)) errors.push(`${c?.id}: invalid map ${c.map}`);
    if (c?.kind !== undefined && !CASE_KINDS.includes(c.kind)) errors.push(`${c?.id}: invalid kind ${c.kind}`);
  }
  return errors;
}

export function assembleFeatures(features, cases) {
  const out = features.map((f) => {
    const { cases: _cases, runtime_cases: _runtime, file: _file, ...rest } = f;
    return { ...rest, cases: [] };
  });
  const byId = new Map(out.map((f) => [f.id, f]));
  const buckets = new Map();
  for (const c of cases ?? []) {
    if (c.map !== 'browser' && c.map !== 'runtime') continue;
    const key = c.map === 'browser' ? 'cases' : 'runtime_cases';
    for (const id of featureIdsOf(c.feature)) {
      const feature = byId.get(id);
      if (!feature) continue;
      const ord = c.map_ord && c.map_ord[id] != null ? c.map_ord[id] : Number.MAX_SAFE_INTEGER;
      const bag = buckets.get(feature) ?? { cases: [], runtime_cases: [] };
      bag[key].push({ id: c.id, ord });
      buckets.set(feature, bag);
    }
  }
  for (const feature of out) {
    const bag = buckets.get(feature) ?? { cases: [], runtime_cases: [] };
    feature.cases = bag.cases
      .sort((a, b) => a.ord - b.ord || a.id.localeCompare(b.id))
      .map((x) => x.id);
    const runtime = bag.runtime_cases
      .sort((a, b) => a.ord - b.ord || a.id.localeCompare(b.id))
      .map((x) => x.id);
    if (runtime.length) feature.runtime_cases = runtime;
  }
  return out;
}

function sameSet(a, b) {
  if (a.size !== b.size) return false;
  for (const x of a) if (!b.has(x)) return false;
  return true;
}

export function convertLegacy(features, casesMd, options = {}) {
  const orphanFeature = options.orphanFeature ?? (() => null);
  const kindOf = options.kindOf ?? (() => 'integration');
  const known = new Set(features.map((f) => f.id));
  const owners = new Map();
  for (const f of features) {
    (f.cases ?? []).forEach((id, ord) => {
      const list = owners.get(id) ?? [];
      list.push({ feature: f.id, map: 'browser', ord });
      owners.set(id, list);
    });
    (f.runtime_cases ?? []).forEach((id, ord) => {
      const list = owners.get(id) ?? [];
      list.push({ feature: f.id, map: 'runtime', ord });
      owners.set(id, list);
    });
  }
  const errors = [];
  const caseDocs = [];
  const seen = new Set();
  for (const row of parseCasesMarkdown(casesMd)) {
    const id = row.cells[0];
    if (!id || seen.has(id)) errors.push(`duplicate or empty case row: ${id}`);
    seen.add(id);
    const owned = owners.get(id) ?? [];
    const maps = new Set(owned.map((o) => o.map));
    if (maps.size > 1) errors.push(`${id}: listed as both browser and runtime`);
    let feature;
    if (owned.length === 1) feature = owned[0].feature;
    else if (owned.length > 1) feature = owned.map((o) => o.feature);
    else {
      const cell = featureCell(row.header, row.cells);
      const parts = cell ? cell.split(/\s*\/\s*/).map((s) => s.trim()).filter(Boolean) : [];
      if (parts.length && parts.every((p) => known.has(p))) feature = parts.length === 1 ? parts[0] : parts;
      else feature = orphanFeature(id, row);
    }
    if (!feature || (Array.isArray(feature) && feature.length === 0)) {
      errors.push(`${id}: feature must exist`);
    }
    const doc = {
      id,
      feature,
      kind: kindOf(id, row),
      group: row.group,
      map: owned.length ? owned[0].map : 'none',
      header: row.header,
      cells: row.cells,
      raw: row.raw,
      line: row.line,
    };
    if (owned.length) {
      doc.map_ord = {};
      for (const o of owned) doc.map_ord[o.feature] = o.ord;
    }
    caseDocs.push(doc);
  }
  for (const id of owners.keys()) {
    if (!seen.has(id)) errors.push(`${id}: in features.json but not in CASES.md`);
  }
  const featureDocs = features.map((f) => {
    const { cases: _cases, runtime_cases: _runtime, ...rest } = f;
    return rest;
  });
  return { featureDocs, caseDocs, errors };
}

export function parityIssues(originalFeatures, casesMd, converted) {
  const issues = [];
  const rows = parseCasesMarkdown(casesMd);
  if (rows.length !== converted.caseDocs.length) {
    issues.push(`case count ${rows.length} != ${converted.caseDocs.length}`);
  }
  const byId = new Map(converted.caseDocs.map((c) => [c.id, c]));
  for (const row of rows) {
    const doc = byId.get(row.cells[0]);
    if (!doc) {
      issues.push(`missing case ${row.cells[0]}`);
      continue;
    }
    if (JSON.stringify(doc.cells) !== JSON.stringify(row.cells)) {
      issues.push(`${row.cells[0]}: cell text differs`);
    }
  }
  const assembled = assembleFeatures(converted.featureDocs, converted.caseDocs);
  const gotById = new Map(assembled.map((f) => [f.id, f]));
  for (const orig of originalFeatures) {
    const got = gotById.get(orig.id);
    if (!got) {
      issues.push(`missing feature ${orig.id}`);
      continue;
    }
    if (!sameSet(new Set(got.cases ?? []), new Set(orig.cases ?? []))) {
      issues.push(`${orig.id}: browser case set differs`);
    }
    if (!sameSet(new Set(got.runtime_cases ?? []), new Set(orig.runtime_cases ?? []))) {
      issues.push(`${orig.id}: runtime case set differs`);
    }
  }
  if (assembled.length !== originalFeatures.length) {
    issues.push(`feature count ${assembled.length} != ${originalFeatures.length}`);
  }
  return issues;
}

export function migrationPlan({ baseFeatures, headFeatures, baseMd, headMd, kindOf, orphanFeature }) {
  const base = convertLegacy(baseFeatures, baseMd, { kindOf, orphanFeature });
  const head = convertLegacy(headFeatures, headMd, { kindOf, orphanFeature });
  const baseCases = new Map(base.caseDocs.map((c) => [c.id, c]));
  const caseWrites = [];
  const caseDeletes = [];
  for (const c of head.caseDocs) {
    const prev = baseCases.get(c.id);
    if (!prev || JSON.stringify(caseBody(prev)) !== JSON.stringify(caseBody(c))) caseWrites.push(c);
    baseCases.delete(c.id);
  }
  for (const id of baseCases.keys()) caseDeletes.push(id);
  const baseFeaturesById = new Map(base.featureDocs.map((f) => [f.id, f]));
  const featureWrites = [];
  const featureDeletes = [];
  for (const f of head.featureDocs) {
    const prev = baseFeaturesById.get(f.id);
    if (!prev || JSON.stringify(prev) !== JSON.stringify(f)) featureWrites.push(f);
    baseFeaturesById.delete(f.id);
  }
  for (const id of baseFeaturesById.keys()) featureDeletes.push(id);
  return {
    caseWrites,
    caseDeletes,
    featureWrites,
    featureDeletes,
    errors: [...base.errors, ...head.errors],
  };
}

function caseBody(c) {
  const { line: _line, ...rest } = c;
  return rest;
}

export function renderCasesMarkdown(cases) {
  const lineOf = (c) => (c.line == null ? Number.MAX_SAFE_INTEGER : c.line);
  const sorted = [...cases].sort((a, b) => lineOf(a) - lineOf(b) || a.id.localeCompare(b.id));
  const parts = [
    '# 用例汇总（生成物，勿手改）',
    '',
    '由 `node web/verification/build-registry.mjs` 从 `docs/testing/cases/` 生成，供人阅读。权威登记是每个用例自己的文件。',
    '',
  ];
  let group = null;
  let headerKey = null;
  for (const c of sorted) {
    if (c.group !== group) {
      parts.push(`## ${c.group || '未分组'}`, '');
      group = c.group;
      headerKey = null;
    }
    const key = JSON.stringify(c.header ?? []);
    if (key !== headerKey && c.header?.length) {
      parts.push(`| ${c.header.join(' | ')} |`);
      parts.push(`|${c.header.map(() => '---').join('|')}|`);
      headerKey = key;
    }
    parts.push(c.raw);
  }
  parts.push('');
  return parts.join('\n');
}

function readYamlJson(file) {
  return JSON.parse(readFileSync(file, 'utf8'));
}

export function loadRegistry(root) {
  const featureDir = path.join(root, 'docs/testing/features');
  const caseDir = path.join(root, 'docs/testing/cases');
  const features = readdirSync(featureDir)
    .filter((name) => name.endsWith('.yaml'))
    .sort()
    .map((name) => ({ ...readYamlJson(path.join(featureDir, name)), file: name }));
  const cases = readdirSync(caseDir)
    .filter((name) => name.endsWith('.yaml'))
    .sort()
    .map((name) => ({ ...readYamlJson(path.join(caseDir, name)), file: name }));
  return { features, cases };
}

export function rustCaseKinds(root) {
  const files = [];
  const crates = path.join(root, 'crates');
  if (!existsSync(crates)) return [];
  walkRs(crates, files);
  const hits = [];
  for (const file of files) {
    const text = readFileSync(file, 'utf8');
    const rel = file.split(path.sep).join('/');
    const base = path.basename(file);
    let where = 'integration';
    if (!rel.includes('/tests/')) where = 'unit';
    else if (base.startsWith('mom_des') || base.startsWith('des_')) where = 'simulation';
    for (const m of text.matchAll(/fn (rt_[a-z0-9_]+)\s*\(/g)) hits.push({ fn: m[1], where });
  }
  return hits;
}

function walkRs(dir, out) {
  for (const name of readdirSync(dir)) {
    if (name === 'target') continue;
    const p = path.join(dir, name);
    if (statSync(p).isDirectory()) walkRs(p, out);
    else if (name.endsWith('.rs')) out.push(p);
  }
}

// 一个 Rust 测试函数对应最长的用例前缀（rt_des_22_ 先于 rt_des_2_）。
export function caseIdForTest(fnName, caseIds) {
  let best = null;
  let bestLen = -1;
  for (const id of caseIds) {
    if (!id.startsWith('RT-')) continue;
    const prefix = `${id.toLowerCase().replaceAll('-', '_')}_`;
    if (fnName.startsWith(prefix) && prefix.length > bestLen) {
      best = id;
      bestLen = prefix.length;
    }
  }
  return best;
}
