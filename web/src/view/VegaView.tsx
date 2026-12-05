// Vega-Lite 渲染（只在出现图表时才加载）：规格由我们的代码从卡片字段映射，不来自模型（V1）。
// 数据是卡片里的快照；断网可渲染（V7）：不请求任何外部地址（$schema 只作标识）。
import { useEffect, useRef } from "react";
import * as vega from "vega";
import { compile } from "vega-lite";

export default function VegaView(props: { rows: Array<Record<string, unknown>>; x: string; y: string; mark: "bar" | "line"; xLabel: string; yLabel: string }) {
  const el = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!el.current) return;
    const spec = compile({
      data: { values: props.rows as any },
      mark: props.mark === "line" ? { type: "line", point: true } : { type: "bar" },
      encoding: {
        x: { field: props.x, type: "nominal", title: props.xLabel, sort: null },
        y: { field: props.y, type: "quantitative", title: props.yLabel },
        tooltip: [
          { field: props.x, type: "nominal", title: props.xLabel },
          { field: props.y, type: "quantitative", title: props.yLabel },
        ],
      },
      width: 320,
      height: 160,
    }).spec;
    const view = new vega.View(vega.parse(spec), { renderer: "svg", container: el.current });
    void view.runAsync();
    return () => {
      view.finalize();
    };
  }, [props.rows, props.x, props.y, props.mark, props.xLabel, props.yLabel]);
  return <div data-testid="view-vega" ref={el} />;
}
