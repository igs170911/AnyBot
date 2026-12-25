import fc from "fast-check";
import { describe, expect, it } from "vitest";
import { patchLines } from "./patch";

describe("patchLines", () => {
  it("numbers lines by the file as it is now, and lines that are gone by how it was", () => {
    const got = patchLines(
      "@@ -4,3 +4,3 @@ fn a()\n same\n-old\n+new\n same\n\\ No newline at end of file\n",
    );
    expect(got).toEqual([
      { kind: "gap", no: 4, text: "" },
      { kind: "same", no: 4, text: "same" },
      { kind: "del", no: 5, text: "old" },
      { kind: "add", no: 5, text: "new" },
      { kind: "same", no: 6, text: "same" },
    ]);
  });

  it("a change from the first line on leaves nothing out before it", () => {
    expect(patchLines("@@ -0,0 +1 @@\n+a\n")).toEqual([
      { kind: "add", no: 1, text: "a" },
    ]);
  });

  it("every line keeps its words, also those that look like part of a patch", () => {
    const word = fc.constantFrom(
      "",
      "+",
      "-",
      " ",
      "@@ -1 +1 @@",
      "\\ x",
      "a b",
    );
    const line = fc.record({
      kind: fc.constantFrom("same", "add", "del"),
      text: word,
    });
    const sign = { same: " ", add: "+", del: "-" } as Record<string, string>;
    fc.assert(
      fc.property(fc.array(line, { minLength: 1 }), (lines) => {
        const patch = `@@ -1,9 +1,9 @@\n${lines.map((l) => `${sign[l.kind]}${l.text}\n`).join("")}`;
        const got = patchLines(patch);
        expect(got.map(({ kind, text }) => ({ kind, text }))).toEqual(lines);
        for (const side of ["now", "was"]) {
          const other = side === "now" ? "del" : "add";
          const nos = lines
            .filter((l) => l.kind !== other)
            .map((_, i) => i + 1);
          if (side === "now")
            expect(
              got.filter((l) => l.kind !== "del").map((l) => l.no),
            ).toEqual(nos);
          else
            for (const l of got.filter((x) => x.kind === "del"))
              expect(nos).toContain(l.no);
        }
      }),
    );
  });
});
