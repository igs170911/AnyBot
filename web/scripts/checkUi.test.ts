// @vitest-environment node
import { mkdirSync, mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { describe, expect, it } from "vitest";
import {
  collect,
  compare,
  countNative,
  countValues,
  exportedComponents,
  isPageFile,
  totals,
  usesPage,
} from "./checkUi.mjs";

describe("countValues in css", () => {
  it("colours_radii_font_sizes_weights_and_spacing_are_counted", () => {
    const c = countValues(
      `.a { color: #fff; background: rgb(0 0 0 / 0.4); border-radius: 10px;
        font-size: 13px; font-weight: 700; padding: 12px 16px; gap: 8px; }`,
      true,
    );
    expect(c).toEqual({
      color: 2,
      radius: 1,
      fontSize: 1,
      fontWeight: 1,
      spacing: 2,
    });
  });
  it("tokens_and_small_values_and_comments_are_free", () => {
    const c = countValues(
      `/* padding: 12px; #fff */
      .a { color: var(--ink); border-radius: var(--r1); font-size: var(--fs-body);
        font-weight: 600; padding: 0 1px 2px var(--s2); margin: calc(var(--s1) / 2);
        gap: 0; font-weight: inherit; }`,
      true,
    );
    expect(Object.values(c).every((n) => n === 0)).toBe(true);
  });
  it("spacing_longhands_count_too", () => {
    const c = countValues(
      ".a { margin-top: 6px; padding-inline: 10px; row-gap: 4px; }",
      true,
    );
    expect(c.spacing).toBe(3);
  });
});

describe("countValues in tsx", () => {
  it("style_objects_are_checked_like_css", () => {
    const c = countValues(
      `const a = { color: "#abc", fontSize: 13, fontWeight: 500, padding: 12, gap: "8px", borderRadius: 4 };
       const b = { fontSize: "var(--fs-body)", fontWeight: 600, padding: 0, gap: 2 };`,
      false,
    );
    expect(c).toEqual({
      color: 1,
      radius: 1,
      fontSize: 1,
      fontWeight: 1,
      spacing: 2,
    });
  });
});

describe("countNative", () => {
  it("counts_native_elements_but_not_file_or_hidden_inputs", () => {
    const text = `<button type="button" onClick={() => go()}>x</button>
      <select><option/></select>
      <details><summary/></details>
      <textarea />
      <input value={a > b ? 1 : 2} />
      <input type="file" />
      <input type="hidden" value="1" />
      <input hidden />
      <Button>ok</Button>`;
    expect(countNative(text)).toBe(5);
  });
});

describe("pages and the design sheet", () => {
  it("only_route_pages_under_features_are_pages", () => {
    expect(isPageFile("features/files/FilesPage.tsx")).toBe(true);
    expect(isPageFile("features/manage/bots/BotsPage.tsx")).toBe(true);
    expect(isPageFile("features/files/FileList.tsx")).toBe(false);
    expect(isPageFile("ui/Page.tsx")).toBe(false);
  });
  it("uses_page_wants_the_ui_import", () => {
    expect(usesPage('import { Page } from "../../ui/Page";')).toBe(true);
    expect(usesPage('import { Pager } from "../../ui/Pager";')).toBe(false);
  });
  it("exported_components_are_the_capitalised_ones", () => {
    expect(
      exportedComponents(
        "export function Dialog() {}\nexport const MENU = 1;\nexport function useX() {}\nexport const Tag = () => null;",
      ),
    ).toEqual(["Dialog", "Tag"]);
  });
});

describe("exportedComponents ignores what has no JSX", () => {
  it("constants_contexts_and_lowercase_are_not_components", () => {
    expect(
      exportedComponents(
        "export const EDGE = 12;\nexport const Ctx = createContext(1);\nexport const Box = memo(function Box() {});\nexport const Row = async () => 1;\nexport function useX() {}",
      ),
    ).toEqual(["Box", "Row"]);
  });
  it("a_ts_file_is_never_counted_for_the_sheet", () => {
    const src = mkdtempSync(path.join(tmpdir(), "check-ui-ts-"));
    mkdirSync(path.join(src, "ui"), { recursive: true });
    writeFileSync(path.join(src, "ui/helper.ts"), "export function Thing() {}");
    expect(collect(src)).toEqual({});
  });
});

describe("collect and compare", () => {
  const tree = () => {
    const src = mkdtempSync(path.join(tmpdir(), "check-ui-"));
    const put = (rel: string, text: string) => {
      mkdirSync(path.dirname(path.join(src, rel)), { recursive: true });
      writeFileSync(path.join(src, rel), text);
    };
    put("theme/theme.css", ".a { color: #fff; }");
    put("ui/Design.tsx", "export function DesignSheet() {}\n// Tag");
    put("ui/Shown.tsx", "export function Shown() {}\nexport function Tag() {}");
    put("ui/Hidden.tsx", "export function Hidden() {}");
    put("ui/Hidden.test.tsx", "<button>");
    put(
      "features/x/XPage.tsx",
      "export function XPage() { return <button/>; }",
    );
    put("features/x/x.css", ".a { padding: 12px; }");
    return src;
  };
  it("collect_skips_theme_and_tests_and_finds_each_kind", () => {
    const found = collect(tree());
    expect(found["theme/theme.css"]).toBeUndefined();
    expect(found["ui/Hidden.test.tsx"]).toBeUndefined();
    expect(found["ui/Hidden.tsx"]).toEqual({ design: 1 });
    expect(found["ui/Shown.tsx"]).toEqual({ design: 1 });
    expect(found["features/x/XPage.tsx"]).toEqual({ native: 1, page: 1 });
    expect(found["features/x/x.css"]).toEqual({ spacing: 1 });
  });
  it("compare_complains_only_above_the_allowed_count", () => {
    const found = { "a.css": { spacing: 3, color: 1 } };
    expect(compare(found, { "a.css": { spacing: 3, color: 1 } })).toEqual([]);
    expect(compare(found, { "a.css": { spacing: 5 } })).toEqual([
      expect.stringContaining("a.css: 1 hard-coded colour"),
    ]);
    expect(compare({ "new.css": { radius: 1 } }, {})).toHaveLength(1);
  });
  it("totals_add_up_per_kind", () => {
    const t = totals({ a: { color: 2, page: 1 }, b: { color: 1 } });
    expect(t.color).toBe(3);
    expect(t.page).toBe(1);
    expect(t.native).toBe(0);
  });
});
