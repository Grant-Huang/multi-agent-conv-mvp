// A2UI 实测页：自定义目录（Column/Text/Metric/Table/VegaChart），ViewSpec 样例直接写成 A2UI 消息。
import React, { useEffect, useState, lazy, Suspense } from 'react';
import { createRoot } from 'react-dom/client';
import { z } from 'zod';
import { MessageProcessor, Catalog } from '@a2ui/web_core';
import { CommonSchemas } from '@a2ui/web_core/v1_0';
import { A2uiSurface, createComponentImplementation } from '@a2ui/react';

const rows = [
  { line: 'SMT-1', oee: 82.5 }, { line: 'SMT-2', oee: 76.1 }, { line: 'SMT-3', oee: 88.9 }, { line: 'DIP-1', oee: 69.4 },
];

// 图表：按需加载 vega-lite / vega，只在出现图表组件时才 import()
const VegaView = lazy(() => import('./VegaView.jsx'));

const Column = createComponentImplementation(
  { name: 'Column', schema: z.object({ children: CommonSchemas.ChildList }) },
  ({ props, buildChild }) => <div data-testid="a2-column">{(props.children ?? []).map((c, i) => <div key={i}>{buildChild(c)}</div>)}</div>
);
const Text = createComponentImplementation(
  { name: 'Text', schema: z.object({ text: CommonSchemas.DynamicString }) },
  ({ props }) => <p data-testid="a2-text">{props.text}</p>
);
const Metric = createComponentImplementation(
  { name: 'Metric', schema: z.object({ label: CommonSchemas.DynamicString, value: CommonSchemas.DynamicString }) },
  ({ props }) => <div data-testid="a2-metric"><b>{props.label}</b> {props.value}</div>
);
const Table = createComponentImplementation(
  { name: 'Table', schema: z.object({ rows: CommonSchemas.DynamicValue }) },
  ({ props }) => (
    <table data-testid="a2-table"><tbody>{(props.rows ?? []).map((r, i) => <tr key={i}><td>{r.line}</td><td>{r.oee}</td></tr>)}</tbody></table>
  )
);
const VegaChart = createComponentImplementation(
  { name: 'VegaChart', schema: z.object({ rows: CommonSchemas.DynamicValue, mark: CommonSchemas.DynamicString }) },
  ({ props }) => (
    <Suspense fallback={<span>加载图表…</span>}>
      <VegaView rows={props.rows ?? []} mark={props.mark ?? 'bar'} />
    </Suspense>
  )
);

const catalog = new Catalog('agentone/poc/v1', '1.0', [Column, Text, Metric, Table, VegaChart], []);

const msgs = (surfaceId, comps) => [
  { version: '1.0', createSurface: { surfaceId, catalogId: catalog.id } },
  { version: '1.0', updateComponents: { surfaceId, components: comps } },
  { version: '1.0', updateDataModel: { surfaceId, path: '/', value: { rows, title: '各产线 OEE', total: '79.2%' } } },
];

const GOOD = msgs('good', [
  { id: 'root', component: 'Column', children: ['t', 'm', 'c', 'tb'] },
  { id: 't', component: 'Text', text: { '@path': '/title' } },
  { id: 'm', component: 'Metric', label: '平均 OEE', value: { '@path': '/total' } },
  { id: 'c', component: 'VegaChart', rows: { '@path': '/rows' }, mark: 'bar' },
  { id: 'tb', component: 'Table', rows: { '@path': '/rows' } },
]);
const UNKNOWN = msgs('unknown', [
  { id: 'root', component: 'Column', children: ['x'] },
  { id: 'x', component: 'HologramChart', rows: { '@path': '/rows' } },
]);
const NEWER = [
  { version: '9.9', createSurface: { surfaceId: 'newer', catalogId: catalog.id } },
];

function Card({ name, messages }) {
  const [state, setState] = useState({ surface: null, errors: [] });
  useEffect(() => {
    const p = new MessageProcessor([catalog]);
    let errors = [];
    // 预检：渲染器遇到不认识的组件既不报错也不画（A2uiSurface 0.15 起“renders nothing”），所以先自己核对组件名
    const unknown = messages.flatMap(m => m.updateComponents?.components ?? []).filter(c => !catalog.components.has(c.component)).map(c => c.component);
    if (unknown.length) errors = [{ code: 'UNKNOWN_COMPONENT', components: unknown }];
    else try { errors = p.processMessagesWithErrors(messages) ?? []; } catch (e) { errors = [{ message: String(e) }]; }
    const surface = Array.from(p.model.surfacesMap.values())[0] ?? null;
    setState({ surface, errors });
  }, []);
  const failed = state.errors.length > 0 || !state.surface;
  return (
    <section data-testid={'card-' + name}>
      <h3>{name}</h3>
      {/* 降级：编译/校验报错，或没有 surface 时，退回“表格 + 提示” */}
      {failed
        ? <div data-testid="fallback"><p>这张图暂时无法显示，已改用表格。</p><table><tbody>{rows.map((r, i) => <tr key={i}><td>{r.line}</td><td>{r.oee}</td></tr>)}</tbody></table><pre data-testid="errs">{JSON.stringify(state.errors).slice(0, 300)}</pre></div>
        : <A2uiSurface surface={state.surface} />}
    </section>
  );
}

createRoot(document.getElementById('root')).render(
  <>
    <Card name="good" messages={GOOD} />
    <Card name="unknown" messages={UNKNOWN} />
    <Card name="newer" messages={NEWER} />
  </>
);
