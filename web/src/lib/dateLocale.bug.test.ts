//! Guard for the fixed date-language bug (#689): a date shown to people follows the interface language, never the browser's.
import { readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";

function sources(dir: string): string[] {
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name);
    if (statSync(path).isDirectory()) return sources(path);
    return /\.tsx?$/.test(name) && !/\.test\.tsx?$/.test(name) ? [path] : [];
  });
}

describe("dates follow the interface language", () => {
  // bug: c77a88f9
  it("no source file formats a Date with the browser's default language", () => {
    const bad = sources("src").flatMap((file) =>
      readFileSync(file, "utf8")
        .split("\n")
        .map((line, n) => ({ at: `${file}:${n + 1}`, line }))
        .filter(({ line }) =>
          /new Date\(.*\)\.toLocale(Date|Time)?String\((\)|undefined|\[\])/.test(
            line,
          ),
        )
        .map(({ at }) => at),
    );
    expect(bad).toEqual([]);
  });
});
