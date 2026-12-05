// 图表卡的 A2UI 渲染层（只读，D-45）：自定义组件目录 agentone/view/v1，只注册
// Column / Text / Metric / Table / Chart，不注册 Button、TextField 等可交互组件。
// 本文件只经 `import()` 按需加载（出现图表卡才加载，不进首屏）；Vega 在 Chart 里再按需加载一层。
//
// 数字只来自数据模型里的快照 rows（V2）：组件树里只有 `@path` 绑定。
// 本地交互（V5）——切指标、柱 / 折线、切换为表格——是 Chart 自己的 React 状态，
// 不走 A2UI 动作，不请求接口，不调模型。
import { Suspense, lazy, useMemo, useState } from "react";
import { z } from "zod";
import { Catalog, MessageProcessor } from "@a2ui/web_core";
import { CommonSchemas } from "@a2ui/web_core/v1_0";
import { A2uiSurface, createComponentImplementation } from "@a2ui/react";
import { CATALOG_ID } from "./precheck";

/** Vega 渲染器：只在真正要画图时才加载（约 269 KB gzip） */
const VegaView = lazy(() => import("./VegaView"));

type Column = { key: string; label: string; unit?: string | null };
type Row = Record<string, string | number | boolean | null>;

const cell = (v: unknown) => (v === null || v === undefined ? "—" : String(v));

function DataTable(props: { columns: Column[]; rows: Row[] }) {
  return (
    <table className="view-table" data-testid="view-table">
      <thead>
        <tr>
          {props.columns.map((c) => (
            <th key={c.key}>{c.unit ? `${c.label}（${c.unit}）` : c.label}</th>
          ))}
        </tr>
      </thead>
      <tbody>
        {props.rows.map((r, i) => (
          <tr key={i}>
            {props.columns.map((c) => (
              <td key={c.key}>{cell(r[c.key])}</td>
            ))}
          </tr>
        ))}
      </tbody>
    </table>
  );
}

const ColumnC = createComponentImplementation(
  { name: "Column", schema: z.object({ children: CommonSchemas.ChildList }) },
  ({ props, buildChild }) => (
    <div className="view-column">
      {(props.children ?? []).map((c: any, i: number) => (
        <div key={i}>{buildChild(c)}</div>
      ))}
    </div>
  ),
);

const TextC = createComponentImplementation(
  { name: "Text", schema: z.object({ text: CommonSchemas.DynamicString }) },
  ({ props }) => <p className="view-text">{props.text}</p>,
);

const MetricC = createComponentImplementation(
  {
    name: "Metric",
    schema: z.object({
      label: CommonSchemas.DynamicString,
      value: CommonSchemas.DynamicValue,
      unit: CommonSchemas.DynamicString,
    }),
  },
  ({ props }) => (
    <div className="view-metric" data-testid="view-metric">
      <span className="muted">{props.label}</span>
      <strong>
        {cell(props.value)}
        {props.unit ? <small> {props.unit}</small> : null}
      </strong>
    </div>
  ),
);

const TableC = createComponentImplementation(
  { name: "Table", schema: z.object({ columns: CommonSchemas.DynamicValue, rows: CommonSchemas.DynamicValue }) },
  ({ props }) => <DataTable columns={(props.columns as Column[]) ?? []} rows={(props.rows as Row[]) ?? []} />,
);

/** 图表：指标切换、柱 / 折线切换、切换为表格——全部本地状态（V5） */
function ChartView(props: { mark: string; x: string; y: string[]; columns: Column[]; rows: Row[] }) {
  const [metric, setMetric] = useState(props.y[0]);
  const [mark, setMark] = useState<"bar" | "line">(props.mark === "line" ? "line" : "bar");
  const [asTable, setAsTable] = useState(false);
  const col = (k: string) => props.columns.find((c) => c.key === k);
  const yCol = col(metric);
  return (
    <div className="view-chart" data-testid="view-chart">
      <div className="view-toolbar" role="toolbar" aria-label="图表操作">
        {props.y.length > 1 &&
          props.y.map((k) => (
            <button
              key={k}
              type="button"
              className={k === metric ? "btn active" : "btn"}
              aria-pressed={k === metric}
              onClick={() => setMetric(k)}
            >
              {col(k)?.label ?? k}
            </button>
          ))}
        <button type="button" className="btn" aria-pressed={mark === "bar"} onClick={() => setMark("bar")}>
          柱状
        </button>
        <button type="button" className="btn" aria-pressed={mark === "line"} onClick={() => setMark("line")}>
          折线
        </button>
        <button type="button" className="btn" aria-pressed={asTable} onClick={() => setAsTable((v) => !v)}>
          {asTable ? "切换为图表" : "切换为表格"}
        </button>
      </div>
      {yCol && (
        <p className="muted view-unit" data-testid="view-unit">
          {yCol.label}
          {yCol.unit ? `（单位：${yCol.unit}）` : ""}
        </p>
      )}
      {asTable ? (
        <DataTable columns={props.columns} rows={props.rows} />
      ) : (
        <Suspense fallback={<span className="muted">加载图表…</span>}>
          <VegaView rows={props.rows} x={props.x} y={metric} mark={mark} xLabel={col(props.x)?.label ?? props.x} yLabel={yCol?.label ?? metric} />
        </Suspense>
      )}
    </div>
  );
}

const ChartC = createComponentImplementation(
  {
    name: "Chart",
    schema: z.object({
      mark: CommonSchemas.DynamicString,
      x: CommonSchemas.DynamicString,
      y: CommonSchemas.DynamicValue,
      columns: CommonSchemas.DynamicValue,
      rows: CommonSchemas.DynamicValue,
    }),
  },
  ({ props }) => (
    <ChartView
      mark={String(props.mark ?? "bar")}
      x={String(props.x ?? "")}
      y={(props.y as string[]) ?? []}
      columns={(props.columns as Column[]) ?? []}
      rows={(props.rows as Row[]) ?? []}
    />
  ),
);

/** 目录必须用带版本的构造（实测 #689）；协议 1.0 */
const catalog = new Catalog(CATALOG_ID, "1.0", [ColumnC, TextC, MetricC, TableC, ChartC], []);

/** 把编译好的 A2UI 消息交给处理器；返回 surface，或失败原因（调用方降级） */
export default function ViewSurface(props: { messages: unknown[]; onError: (reason: string) => void }) {
  const state = useMemo(() => {
    try {
      const p = new MessageProcessor([catalog]);
      const errors = p.processMessagesWithErrors(props.messages as any) ?? [];
      const surface = Array.from(p.model.surfacesMap.values())[0] ?? null;
      return { surface, errors };
    } catch (e) {
      return { surface: null, errors: [{ message: String(e) }] };
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [props.messages]);
  if (!state.surface || state.errors.length > 0) {
    // 渲染期间不能直接 setState；交给调用方在 effect 里处理
    queueMicrotask(() => props.onError(JSON.stringify(state.errors).slice(0, 200) || "没有 surface"));
    return null;
  }
  return <A2uiSurface surface={state.surface} />;
}
