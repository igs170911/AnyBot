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
          if (
            /[㐀-鿿：，、（）「」・]/.test(v) &&
            !p.startsWith("system.language")
          )
            bad.push(`${p}${k}`);
        } else walkObj(v as object, `${p}${k}.`);
      }
    };
    walkObj(en, "");
    expect(bad).toEqual([]);
  });

  // INV-lang-1
  it("both_languages_have_the_same_keys_and_the_same_placeholders", () => {
    const leaves = (o: object, p = ""): [string, string][] =>
      Object.entries(o).flatMap(([k, v]) =>
        typeof v === "string"
          ? [[`${p}${k}`, v] as [string, string]]
          : leaves(v as object, `${p}${k}.`),
      );
    const holes = (v: string) =>
      [...v.matchAll(/\{(\w+)\}/g)].map((m) => m[1]).sort();
    const en2 = new Map(leaves(en));
    // rule syntax and a date written per language, on purpose
    const same = new Set([
      "palette.when.date",
      "gate.workdir",
      "gate.rules.targetFile",
    ]);
    const bad: string[] = [];
    for (const [k, zh] of leaves(zhTW)) {
      const e = en2.get(k);
      if (e === undefined) bad.push(`missing in en: ${k}`);
      else if (!same.has(k) && holes(zh).join() !== holes(e).join())
        bad.push(`placeholders differ: ${k}`);
    }
    expect(bad).toEqual([]);
  });

  it("the_names_built_from_an_id_exist_for_every_id", () => {
    // keys like avatar.item.<id> and chat.steps.<state> are made at run time
    const need: string[] = [];
    const ids: Record<string, string[]> = {
      "chat.steps": [
        "waiting",
        "running",
        "done",
        "failed",
        "denied",
        "stopped",
        "unknown",
      ],
      "chat.err": ["fallback", "retry", "later", "usage", "models", "bot"],
      "security.kind": [
        "service_key",
        "command_key",
        "login",
        "card",
        "contact",
      ],
      "face.tabs": ["shape", "color", "expr", "wear", "pattern"],
    };
    for (const [group, list] of Object.entries(ids))
      for (const id of list)
        if (!has(en, `${group}.${id}`)) need.push(`${group}.${id}`);
    for (const slot of ["head", "face", "neck", "hand", "back"])
      if (!has(en, `avatar.slot.${slot}`)) need.push(`avatar.slot.${slot}`);
    expect(need).toEqual([]);
  });
});
