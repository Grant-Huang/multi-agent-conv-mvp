const fs = require('fs'), path = require('path'), cp = require('child_process');
function closure(root) {
  const seen = new Map();
  (function walk(name, from) {
    let dir = from;
    // 按 node_modules 解析规则向上找
    while (true) {
      const p = path.join(dir, 'node_modules', name, 'package.json');
      if (fs.existsSync(p)) {
        const pj = JSON.parse(fs.readFileSync(p, 'utf8'));
        const key = pj.name + '@' + pj.version;
        if (seen.has(key)) return;
        let lic = pj.license || (pj.licenses && pj.licenses.map(l => l.type).join(' OR ')) || 'UNKNOWN';
        if (typeof lic === 'object') lic = lic.type;
        seen.set(key, lic);
        for (const d of Object.keys({ ...pj.dependencies })) walk(d, path.dirname(p));
        return;
      }
      const up = path.dirname(dir); if (up === dir) return; dir = up;
    }
  })(root, process.cwd());
  return seen;
}
for (const [label, roots] of [['gpt-vis', ['@antv/gpt-vis']], ['vega', ['vega', 'vega-lite', 'vega-embed']]]) {
  const all = new Map(); for (const r of roots) for (const [k, v] of closure(r)) all.set(k, v);
  const byLic = {}; for (const [k, v] of all) (byLic[v] ||= []).push(k);
  console.log(label, '依赖包数', all.size);
  for (const [l, ks] of Object.entries(byLic).sort((a, b) => b[1].length - a[1].length)) console.log('  ', l, ks.length, /GPL|UNKNOWN|SEE|CC-BY|Commons/i.test(l) ? ' <== ' + ks.join(',') : '');
}
