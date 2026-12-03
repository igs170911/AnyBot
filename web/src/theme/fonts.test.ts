import { readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";

function cssFiles(dir: string): string[] {
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name);
    if (statSync(path).isDirectory()) return cssFiles(path);
    return path.endsWith(".css") ? [path] : [];
  });
}

describe("fonts", () => {
  it("every_stylesheet_uses_the_font_tokens_not_a_named_font", () => {
    const stray: string[] = [];
    for (const file of cssFiles("src")) {
      if (file.endsWith(join("theme", "theme.css"))) continue;
      for (const m of readFileSync(file, "utf8").matchAll(
        /font-family:\s*([^;]+);/g,
      )) {
        const value = m[1].trim();
        if (!/^(var\(--[\w-]+\)|inherit)$/.test(value)) {
          stray.push(`${file}: ${value}`);
        }
      }
    }
    expect(stray).toEqual([]);
  });

  it("the_answer_font_is_the_rounded_ui_font", () => {
    const theme = readFileSync("src/theme/theme.css", "utf8");
    expect(theme).toMatch(/--font-answer:\s*var\(--font-ui\);/);
    expect(theme).not.toMatch(/Serif/);
  });
});
