// The counting and comparing behind check-ui.mjs (docs/UI.md 第十節), kept apart so it can be tested.
import { readdirSync, readFileSync } from "node:fs";
import path from "node:path";

export const KINDS = [
  "color",
  "radius",
  "fontSize",
  "fontWeight",
  "spacing",
  "native",
  "page",
  "design",
];

/** Never counted: the tokens themselves, pixel art and brand marks need raw values. */
const SKIP = ["theme/", "avatar/", "ui/brand/"];
const SPACING_OK = new Set([0, 1, 2]);
const NATIVE = /<(button|select|details|textarea|input)\b/g;

const stripComments = (text) => text.replace(/\/\*[\s\S]*?\*\//g, "");
const unquote = (v) =>
  v
    .trim()
    .replace(/^["'`]|["'`,]$/g, "")
    .trim();

function* walk(dir) {
  for (const e of readdirSync(dir, { withFileTypes: true })) {
    const p = path.join(dir, e.name);
    if (e.isDirectory()) yield* walk(p);
    else if (/\.(css|tsx?)$/.test(e.name) && !/\.test(util)?\./.test(e.name))
      yield p;
  }
}

/** The end of a JSX tag that starts at `from`: the first `>` outside braces and quotes. */
function tagEnd(text, from) {
  let depth = 0;
  let quote = "";
  for (let i = from; i < text.length; i++) {
    const c = text[i];
    if (quote) {
      if (c === quote) quote = "";
    } else if (c === '"' || c === "'" || c === "`") quote = c;
    else if (c === "{") depth++;
    else if (c === "}") depth--;
    else if (c === ">" && depth === 0) return i;
  }
  return text.length;
}

/** Native form elements in a feature's JSX; `type="file"` and `hidden` inputs are fine. */
export function countNative(text) {
  let n = 0;
  for (const m of text.matchAll(NATIVE)) {
    if (m[1] === "input") {
      const tag = text.slice(m.index, tagEnd(text, m.index));
      if (/type=["']file["']|type=["']hidden["']|\shidden(\s|=|\/|$)/.test(tag))
        continue;
    }
    n++;
  }
  return n;
}

const bad = (list, ok) => list.filter((v) => !ok(unquote(v))).length;

function pxOutsideTokens(value) {
  for (const m of value.matchAll(/(\d*\.?\d+)px/g))
    if (!SPACING_OK.has(Number(m[1]))) return true;
  return false;
}

/** The hard-coded values in one css or tsx file (all kinds but `native`, `page`, `design`). */
export function countValues(text, css) {
  const t = stripComments(text);
  const all = (re) => [...t.matchAll(re)].map((m) => m[1] ?? m[0]);
  const hex = css
    ? t.match(/(?<![\w&])#[0-9a-fA-F]{3,8}\b/g)
    : t.match(/["'`]#[0-9a-fA-F]{3,8}["'`]/g);
  const rgb = css ? t.match(/\brgba?\(/g) : t.match(/["'`]rgba?\(/g);
  const radius = css
    ? t.match(/border-radius:\s*\d+(\.\d+)?px/g)
    : t.match(/borderRadius:\s*["']?\d+/g);
  const size = all(css ? /font-size:\s*([^;}]+)/g : /fontSize:\s*([^,}\n]+)/g);
  const weight = all(
    css ? /font-weight:\s*([^;}]+)/g : /fontWeight:\s*([^,}\n]+)/g,
  );
  const space = all(
    css
      ? /(?:^|[\s;{])(?:padding|margin|gap|row-gap|column-gap)(?:-(?:top|right|bottom|left|inline|block)(?:-(?:start|end))?)?\s*:\s*([^;}]+)/g
      : /\b(?:padding|margin|gap)\w*:\s*(["'`][^"'`]+["'`]|\d+)/g,
  );
  return {
    color: (hex ?? []).length + (rgb ?? []).length,
    radius: (radius ?? []).length,
    fontSize: bad(size, (v) => /^var\(--fs-/.test(v) || v === "inherit"),
    fontWeight: bad(weight, (v) =>
      ["400", "600", "normal", "inherit"].includes(v),
    ),
    spacing: space.filter((v) =>
      /^\d+$/.test(unquote(v))
        ? !SPACING_OK.has(Number(unquote(v)))
        : pxOutsideTokens(v),
    ).length,
  };
}

/** `features/<f>/…Page.tsx` is a routed page and must be framed by ui/Page. */
export const isPageFile = (rel) =>
  /^features\/[^/]+\/(?:.*\/)?\w*Page\.tsx$/.test(rel);
export const usesPage = (text) => /\bui\/Page["']/.test(text);

/**
 * Names a `ui/` file exports as components, to look up on #/design: a capitalised
 * `function`, or a capitalised `const` that is an arrow function, `memo` or
 * `forwardRef`. Constants (`MENU`), contexts and plain `.ts` files hold no JSX
 * and so have nothing to show.
 */
export function exportedComponents(text) {
  const fn = [...text.matchAll(/export function ([A-Z]\w*)/g)].map((m) => m[1]);
  const arrow = [
    ...text.matchAll(
      /export const ([A-Z]\w*)\s*(?::[^=]+)?=\s*(?:\(|async\b|memo\(|forwardRef\(|\w+\s*=>)/g,
    ),
  ].map((m) => m[1]);
  return [...fn, ...arrow].filter((n) => /[a-z]/.test(n));
}

/** Every counted file under `src`, with its counts (zero kinds left out). */
export function collect(src) {
  const files = [...walk(src)].map((f) => ({
    f,
    rel: path.relative(src, f).split(path.sep).join("/"),
  }));
  const sheet = files
    .filter((x) => /^ui\/Design\w*\.tsx$/.test(x.rel))
    .map((x) => readFileSync(x.f, "utf8"))
    .join("\n");
  const found = {};
  for (const { f, rel } of files) {
    if (SKIP.some((s) => rel.startsWith(s))) continue;
    const text = readFileSync(f, "utf8");
    const css = f.endsWith(".css");
    const c = { ...countValues(text, css), native: 0, page: 0, design: 0 };
    if (rel.startsWith("features/") && !css) c.native = countNative(text);
    if (isPageFile(rel) && !usesPage(text)) c.page = 1;
    if (
      rel.startsWith("ui/") &&
      f.endsWith(".tsx") &&
      !/^ui\/Design\w*\.tsx$/.test(rel)
    )
      c.design = exportedComponents(text).filter(
        (n) => !new RegExp(`\\b${n}\\b`).test(sheet),
      ).length;
    const nonzero = Object.fromEntries(
      Object.entries(c).filter(([, v]) => v > 0),
    );
    if (Object.keys(nonzero).length) found[rel] = nonzero;
  }
  return found;
}

const WHAT = {
  color: "hard-coded colour (hex or rgb)",
  radius: "border-radius px",
  fontSize: "font-size that is not var(--fs-*)",
  fontWeight: "font-weight other than 400 or 600",
  spacing: "padding/margin/gap px (0, 1px, 2px are fine)",
  native: "native button/select/details/textarea/input (use ui/)",
  page: "routed page without ui/Page",
  design: "ui/ component missing from #/design (DesignSheet)",
};

/** The complaints, one per file and kind that went above what the allow list says. */
export function compare(found, allow) {
  const out = [];
  for (const [rel, c] of Object.entries(found))
    for (const k of KINDS) {
      const have = c[k] ?? 0;
      const ok = allow[rel]?.[k] ?? 0;
      if (have > ok)
        out.push(`${rel}: ${have} ${WHAT[k]} (allowed ${ok}); see docs/UI.md`);
    }
  return out;
}

/** Total per kind, for reporting. */
export function totals(found) {
  const t = Object.fromEntries(KINDS.map((k) => [k, 0]));
  for (const c of Object.values(found))
    for (const k of KINDS) t[k] += c[k] ?? 0;
  return t;
}
