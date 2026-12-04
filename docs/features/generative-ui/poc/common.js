import { rows, metrics } from './data.js';
// 表格替代（无障碍）：两个引擎共用同一份实现
export function renderTable(el, metric) {
  el.innerHTML = '<table data-testid="alt-table"><thead><tr><th>产线</th><th>' + metrics[metric] + '</th></tr></thead><tbody>' +
    rows.map(r => `<tr><td>${r.line}</td><td>${r[metric]}</td></tr>`).join('') + '</tbody></table>';
}
export function controls(onChange) {
  const st = { metric: 'oee', type: 'column', table: false };
  const bar = document.getElementById('controls');
  bar.innerHTML = `
    <select id="metric">${Object.entries(metrics).map(([k, v]) => `<option value="${k}">${v}</option>`).join('')}</select>
    <select id="ctype"><option value="column">柱状</option><option value="line">折线</option></select>
    <button id="tbl">切换为表格</button>`;
  bar.querySelector('#metric').onchange = e => { st.metric = e.target.value; onChange(st); };
  bar.querySelector('#ctype').onchange = e => { st.type = e.target.value; onChange(st); };
  bar.querySelector('#tbl').onclick = () => { st.table = !st.table; onChange(st); };
  onChange(st);
}
