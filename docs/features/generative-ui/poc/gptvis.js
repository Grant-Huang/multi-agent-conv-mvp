import { GPTVis } from '@antv/gpt-vis';
import { rows, metrics } from './data.js';
import { controls, renderTable } from './common.js';
window.__renders = 0; window.__selected = null; window.__chartReady = false;
let chart;
function draw(st) {
  const chartEl = document.getElementById('chart'), alt = document.getElementById('alt');
  chartEl.hidden = st.table; alt.hidden = !st.table;
  if (st.table) { renderTable(alt, st.metric); return; }
  chart?.destroy();
  // wrapper:true 时 onChartReady 会给出底层 G2 实例，用来试“选中事件”
  chart = new GPTVis({ container: '#chart', width: 520, height: 320, wrapper: false });
  chart.render({ type: st.type, title: metrics[st.metric], data: rows.map(r => ({ category: r.line, time: r.line, value: r[st.metric] })) });
  window.__renders++;
}
controls(draw);
