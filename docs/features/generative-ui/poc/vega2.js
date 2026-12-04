// 不用 vega-embed，直接 vega-lite 编译 + vega 视图：更小，且没有 vega-embed 的“编辑器外链”菜单
import * as vega from 'vega';
import { compile } from 'vega-lite';
import { rows } from './data.js';
const vl = compile({ data: { values: rows }, mark: 'bar', encoding: { x: { field: 'line', type: 'nominal' }, y: { field: 'oee', type: 'quantitative' } } }).spec;
new vega.View(vega.parse(vl), { renderer: 'svg', container: '#chart' }).runAsync();
