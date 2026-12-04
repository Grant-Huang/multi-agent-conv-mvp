// Vega-Lite 自定义组件：vega-lite 编译 + vega View；选中事件通过 addSignalListener 对外
import React, { useEffect, useRef } from 'react';
import * as vega from 'vega';
import { compile } from 'vega-lite';
export default function VegaView({ rows, mark }) {
  const el = useRef(null);
  useEffect(() => {
    const spec = compile({
      $schema: 'https://vega.github.io/schema/vega-lite/v6.json', // 仅作标识，不会被请求
      data: { values: rows }, mark: { type: mark },
      params: [{ name: 'pick', select: { type: 'point', fields: ['line'] } }],
      encoding: { x: { field: 'line', type: 'nominal' }, y: { field: 'oee', type: 'quantitative' }, opacity: { condition: { param: 'pick', value: 1 }, value: 0.6 } },
      width: 320, height: 160,
    }).spec;
    const view = new vega.View(vega.parse(spec), { renderer: 'svg', container: el.current });
    window.__selected = [];
    view.addSignalListener('pick', (_n, v) => { window.__selected.push(v); });
    window.__vegaView = view;
    view.runAsync();
    return () => view.finalize();
  }, [rows, mark]);
  return <div data-testid="vega" ref={el} />;
}
