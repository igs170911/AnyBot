import { describe, expect, it } from "vitest";
import { lacking, lacksNote, needName, needWhy } from "./needs";

describe("needs", () => {
  // FR-set-34
  it("a_machine_names_what_it_lacks_and_where_to_install_it", () => {
    const report = {
      items: [
        { id: "browser", state: "ok" as const },
        { id: "libreoffice", state: "missing" as const },
        { id: "cjk_font", state: "old" as const },
        { id: "screen_driver", state: "missing" as const },
      ],
    };
    expect(lacking(report).map((i) => i.id)).toEqual([
      "libreoffice",
      "cjk_font",
      "screen_driver",
    ]);
    // this computer's row has its own 「安裝」 button beside it (11911adc): no pointer to the system page
    expect(lacksNote(report, true)).toBe("缺：LibreOffice、中文字型");
    expect(lacksNote(report, false)).toContain("在那台重跑一鍵安裝");
    expect(lacksNote({ items: [report.items[3]] }, false)).toBeNull();
    // the external agents run on the host: a hand without Node.js lacks nothing
    const node = { items: [{ id: "node", state: "missing" as const }] };
    expect(lacksNote(node, false)).toBeNull();
    expect(lacksNote(node, true)).toContain("Node.js");
    expect(lacksNote(undefined, true)).toBeNull();
    expect(needName("python_libs")).toBe("技能的 Python 套件");
    expect(needWhy("browser")).toBe("沒有的話 Bot 不能用瀏覽器");
  });
});
