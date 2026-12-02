import { readdirSync, readFileSync } from "node:fs";
import path from "node:path";
import { describe, expect, it } from "vitest";
import { en } from "./en";
import { zhTW } from "./zh-TW";

const SRC = path.resolve(import.meta.dirname, "..");

function* walk(dir: string): Generator<string> {
  for (const e of readdirSync(dir, { withFileTypes: true })) {
    const p = path.join(dir, e.name);
    if (e.isDirectory()) yield* walk(p);
    else if (/\.tsx?$/.test(e.name) && !/\.test\./.test(e.name)) yield p;
  }
}

function has(table: object, key: string): boolean {
  let node: unknown = table;
  for (const part of key.split(".")) {
    if (typeof node !== "object" || node === null) return false;
    node = (node as Record<string, unknown>)[part];
  }
  return typeof node === "string";
}

describe("t() coverage", () => {
  it("every_key_written_as_a_literal_exists_in_both_languages", () => {
    const missing: string[] = [];
    for (const f of walk(SRC)) {
      const text = readFileSync(f, "utf8");
      for (const m of text.matchAll(/\bt\(\s*"([a-zA-Z0-9_.]+)"/g)) {
        const key = m[1] ?? "";
        if (!has(zhTW, key) || !has(en, key)) {
          missing.push(`${path.relative(SRC, f)}: ${key}`);
        }
      }
    }
    expect(missing).toEqual([]);
  });

  it("the_english_catalog_has_no_chinese_except_language_names", () => {
    const bad: string[] = [];
    const walkObj = (o: object, p: string) => {
      for (const [k, v] of Object.entries(o)) {
        if (typeof v === "string") {
          if (/[㐀-鿿]/.test(v) && !p.startsWith("system.language"))
            bad.push(`${p}${k}`);
        } else walkObj(v as object, `${p}${k}.`);
      }
    };
    walkObj(en, "");
    expect(bad).toEqual([]);
  });
});
