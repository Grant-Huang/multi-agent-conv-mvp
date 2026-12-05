// 图表卡（ChatCard::View）：先预检，通过才按需加载 A2UI 渲染器；任何一步失败都降级为
// “表格 + 一句提示”，数据来自卡里的快照 rows（V14、REQ-14）。
import { Suspense, lazy, useEffect, useMemo, useState } from "react";
import type { ViewCard } from "../bindings/ViewCard";
import { precheckView } from "./precheck";

/** A2UI 渲染器 + 组件目录：按需加载（约 +106 KB gzip，不进首屏） */
const ViewSurface = lazy(() => import("./ViewSurface"));

const cell = (v: unknown) => (v === null || v === undefined ? "—" : String(v));

/** 降级显示：一句提示 + 完整数据表 + 数据身份（截至时间、口径） */
function FallbackTable({ view }: { view: ViewCard }) {
  return (
    <div className="view-fallback" data-testid="view-fallback">
      <p className="muted">这张图暂时无法显示，已改用表格。</p>
      <p className="muted">
        截至 {view.as_of} · {view.caliber}
      </p>
      <table className="view-table">
        <thead>
          <tr>
            {view.columns.map((c) => (
              <th key={c.key}>{c.unit ? `${c.label}（${c.unit}）` : c.label}</th>
            ))}
          </tr>
        </thead>
        <tbody>
          {view.rows.map((r, i) => (
            <tr key={i}>
              {view.columns.map((c) => (
                <td key={c.key}>{cell(r[c.key])}</td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

export function ViewCardView({ view }: { view: ViewCard }) {
  const check = useMemo(() => precheckView(view), [view]);
  const [renderFailed, setRenderFailed] = useState<string | null>(null);
  // 降级原因只进控制台，界面统一一句话
  useEffect(() => {
    if (!check.ok) console.warn("[view-card] 降级：", check.reason);
    else if (renderFailed) console.warn("[view-card] 渲染失败，降级：", renderFailed);
  }, [check, renderFailed]);

  return (
    <section className="view-card" role="region" aria-label={`图表卡：${view.title}`} data-testid="view-card" data-view-id={view.view_id}>
      {!check.ok || renderFailed ? (
        <>
          <h3 className="view-title">{view.title}</h3>
          <FallbackTable view={view} />
        </>
      ) : (
        <Suspense fallback={<span className="muted">加载图表…</span>}>
          <ViewSurface messages={view.a2ui} onError={setRenderFailed} />
        </Suspense>
      )}
    </section>
  );
}
