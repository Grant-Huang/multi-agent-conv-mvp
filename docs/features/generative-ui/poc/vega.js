import embed from 'vega-embed';
import { rows, metrics } from './data.js';
import { controls, renderTable } from './common.js';
window.__renders = 0; window.__selected = null;
async function draw(st) {
  const chartEl = document.getElementById('chart'), alt = document.getElementById('alt');
  chartEl.hidden = st.table; alt.hidden = !st.table;
  if (st.table) { renderTable(alt, st.metric); return; }
  const spec = {
    $schema: 'https://vega.github.io/schema/vega-lite/v5.json', // 仅是标识，不会被请求
    width: 440, height: 240, title: metrics[st.metric], data: { values: rows },
    params: [{ name: 'pick', select: { type: 'point', fields: ['line'], on: 'click' } }],
    mark: st.type === 'line' ? { type: 'line', point: true } : { type: 'bar' },
    encoding: { x: { field: 'line', type: 'nominal' }, y: { field: st.metric, type: 'quantitative' },
      opacity: { condition: { param: 'pick', value: 1 }, value: 0.6 } },
  };
  const r = await embed('#chart', spec, { actions: false, renderer: 'svg' });
  r.view.addSignalListener('pick', (_n, v) => { window.__selected = v?.line ?? null; });
  window.__renders++;
}
controls(draw);
