import { describe, expect, it } from "vitest";
import { parseCsv } from "./csv";

describe("parseCsv", () => {
  it("reads_quotes_commas_and_newlines_inside_cells", () => {
    const rows = parseCsv('a,b\r\n"x, y","say ""hi"""\n1,2', ",");
    expect(rows).toEqual([
      ["a", "b"],
      ["x, y", 'say "hi"'],
      ["1", "2"],
    ]);
  });

  it("reads_tabs_and_stops_at_the_row_limit", () => {
    expect(parseCsv("a\tb\nc\td", "\t")).toEqual([
      ["a", "b"],
      ["c", "d"],
    ]);
    const many = Array.from({ length: 10 }, (_, i) => String(i)).join("\n");
    expect(parseCsv(many, ",", 3).length).toBe(3);
  });
});
