import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";

type Tokens = Record<string, string>;

function tokens(selector: string): Tokens {
  const css = readFileSync("src/theme/theme.css", "utf8");
  const at = css.indexOf(selector);
  const block = css.slice(at, css.indexOf("}", at));
  return Object.fromEntries(
    [...block.matchAll(/--([\w-]+):\s*(#[0-9a-f]{6});/g)].map((m) => [
      m[1],
      m[2],
    ]),
  );
}

function luminance(hex: string): number {
  const [r, g, b] = [1, 3, 5]
    .map((i) => Number.parseInt(hex.slice(i, i + 2), 16) / 255)
    .map((v) => (v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4));
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

function contrast(a: string, b: string): number {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (hi + 0.05) / (lo + 0.05);
}

/** Text colour, then every background it is written on. */
const PAIRS: [string, string[]][] = [
  ["ink", ["paper", "card", "raise"]],
  ["sub", ["paper", "card", "raise"]],
  ["st-ok", ["st-ok-bg", "card"]],
  ["st-wait", ["st-wait-bg", "amberbg", "card", "paper", "raise"]],
  ["st-error", ["st-error-bg", "card", "paper", "raise"]],
  ["st-untested", ["st-untested-bg", "card"]],
  ["st-running", ["st-running-bg", "card", "paper", "raise"]],
  ...["comment", "keyword", "string", "number", "title", "type"].map(
    (n): [string, string[]] => [`syn-${n}`, ["raise"]],
  ),
];

describe("contrast", () => {
  it.each([
    ["light", ':root[data-theme="light"]'],
    ["dark", ':root[data-theme="dark"]'],
  ])(
    "every_text_colour_of_the_%s_theme_reads_at_4_5_or_more",
    (_, selector) => {
      const v = tokens(selector);
      const weak = PAIRS.flatMap(([text, grounds]) =>
        grounds
          .map((g) => ({
            on: `${text} on ${g}`,
            ratio: contrast(v[text], v[g]),
          }))
          .filter((p) => !(p.ratio >= 4.5))
          .map((p) => `${p.on}: ${p.ratio.toFixed(2)}`),
      );
      expect(weak).toEqual([]);
    },
  );
});
