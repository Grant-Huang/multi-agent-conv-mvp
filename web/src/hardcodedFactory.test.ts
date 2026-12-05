// UT-HARDFACTORY（#766 SW-10 前端部分，D-116/D-131）：写死的工厂与设备数据只允许出现在
// “测试与离线预览专用”的文件里；新文件不得再写死（新增测试也不得写死工厂数据）。
import { describe, expect, it } from "vitest";

const HARD = /CNC-[A-Z0-9]+|SMT-0\d|plant-[a-z]+/;
const MARK = "测试与离线预览专用";

/** 整份文件都是夹具：文件头必须写 MARK。 */
const FIXTURE_FILES = [
  "desktop/mockData.ts",
  "desktop/evidenceMock.ts",
  "desktop/momWorkbenchData.ts",
  "desktop/acceptMock.ts",
  "desktop/AcceptMockPanel.tsx",
  "desktop/VoiceMockPanel.tsx",
  "desktop/voiceRemoteAsr.ts",
];
/** 正式代码里的少量出现，逐个说明理由；新增须同步写理由（并在评审时说明）。 */
const ALLOWED_MIXED: Record<string, string> = {
  "App.tsx": "SMT-03 入口只在 testFixtures 为真时渲染（#596 U-02）",
  "desktop/WorkspaceView.tsx": "仅 FIXTURE_TASK_IDS 内的任务才显示模拟内容并标“模拟”",
  "desktop/MomWorkbench.tsx": "plant-a / plant-east 是传给世界绑定接口的工厂参数，不是界面文字；看板的写死世界与事项见 momWorkbenchData.ts（#766 待换成从模拟世界读取）",
  "api.ts": "X-WA-Site 请求头的站点参数",
};

/** 用 Vite 的 glob 读源码文本（不依赖 node 类型）；排除测试与生成的绑定。 */
const SOURCES = import.meta.glob(
  ["./**/*.{ts,tsx}", "!./**/*.test.{ts,tsx}", "!./bindings/**"],
  { query: "?raw", import: "default", eager: true },
) as Record<string, string>;
const read = (f: string): string => SOURCES[`./${f}`] ?? "";

describe("UT-HARDFACTORY", () => {
  const files = Object.keys(SOURCES).map((p) => p.slice(2));

  it("夹具文件的文件头注明“测试与离线预览专用”", () => {
    for (const f of FIXTURE_FILES) {
      const head = read(f).split("\n").slice(0, 6).join("\n");
      expect(head, `${f} 文件头缺少“${MARK}”`).toContain(MARK);
    }
  });

  it("写死的工厂/设备数据只出现在登记过的文件里", () => {
    const known = new Set([...FIXTURE_FILES, ...Object.keys(ALLOWED_MIXED)]);
    const stray = files.filter((f) => !known.has(f) && HARD.test(read(f)));
    expect(stray, `这些文件写死了工厂/设备数据：${stray.join("、")}`).toEqual([]);
  });

  it("登记的夹具文件确实含写死数据（防止登记表失真）", () => {
    for (const f of FIXTURE_FILES) {
      const text = read(f);
      expect(HARD.test(text) || /TASK-2026|world-/.test(text), `${f} 已无写死数据，请从登记表移除`).toBe(true);
    }
  });
});
