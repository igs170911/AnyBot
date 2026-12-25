import { beforeEach, describe, expect, it } from "vitest";
import { t } from "../../../i18n";
import {
  askFor,
  isOn,
  type LineNote,
  notesOf,
  putNote,
  setNotes,
} from "./notes";

const note = (over: Partial<LineNote> = {}): LineNote => ({
  path: "src/a.ts",
  gone: false,
  no: 3,
  code: "  let x = 1;",
  text: "用 const",
  ...over,
});

beforeEach(() => setNotes(1, []));

describe("notes on lines", () => {
  it("one note per line: writing again replaces it, an empty one takes it away", () => {
    putNote(1, note());
    putNote(1, note({ text: " 改名 " }));
    putNote(1, note({ no: 4 }));
    expect(notesOf(1).map((n) => [n.no, n.text])).toEqual([
      [3, "改名"],
      [4, "用 const"],
    ]);
    putNote(1, note({ text: "  " }));
    expect(notesOf(1)).toHaveLength(1);
    expect(notesOf(2)).toHaveLength(0);
  });

  it("belongs to a line only while it reads the same", () => {
    const line = { kind: "add", no: 3, text: "  let x = 1;" } as const;
    expect(isOn(note(), line)).toBe(true);
    expect(isOn(note(), { ...line, text: "let y" })).toBe(false);
    expect(isOn(note(), { ...line, kind: "del" })).toBe(false);
    expect(isOn(note({ gone: true }), { ...line, kind: "del" })).toBe(true);
  });

  it("asks for all of them in one message, by file and line", () => {
    const said = askFor([
      note({ path: "src/b.ts", no: 9, code: "", text: "多一行空的" }),
      note({ no: 12, gone: true, code: "old()", text: "留著" }),
      note(),
    ]);
    expect(said).toBe(
      [
        t("changes.ask"),
        "1. src/a.ts:3\n> let x = 1;\n用 const",
        `2. ${t("changes.goneLine", { path: "src/a.ts", no: 12 })}\n> old()\n留著`,
        "3. src/b.ts:9\n多一行空的",
      ].join("\n\n"),
    );
  });
});
