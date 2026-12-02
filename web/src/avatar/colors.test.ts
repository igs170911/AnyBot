import { beforeEach, describe, expect, it } from "vitest";
import {
  ALL_COLORS,
  fromHsv,
  PALETTES,
  parseHex,
  recentColors,
  rememberColor,
  toHsv,
  withHue,
} from "./colors";
import { paletteLabel } from "./names";
import { spriteOf } from "./pix";

describe("colours", () => {
  it("palettes_have_five_sets_of_valid_colours", () => {
    expect(PALETTES.map((p) => paletteLabel(p.id))).toEqual([
      "街頭",
      "霓虹",
      "粉彩",
      "大地",
      "黑白",
    ]);
    for (const c of ALL_COLORS) expect(c).toMatch(/^#[0-9a-f]{6}$/);
  });

  it("hex_input_accepts_short_and_loose_forms", () => {
    expect(parseHex("#ABC")).toBe("#aabbcc");
    expect(parseHex("ff2fb9")).toBe("#ff2fb9");
    expect(parseHex(" #FF2FB9 ")).toBe("#ff2fb9");
    expect(parseHex("#12")).toBeNull();
    expect(parseHex("red")).toBeNull();
  });

  it("hue_round_trips_and_withHue_keeps_colour_family", () => {
    for (const c of ["#ff0000", "#00ff00", "#2f6bff", "#ff2fb9"]) {
      const [h, s, v] = toHsv(c);
      const back = fromHsv(h, s, v);
      for (const i of [1, 3, 5]) {
        const d =
          Number.parseInt(back.slice(i, i + 2), 16) -
          Number.parseInt(c.slice(i, i + 2), 16);
        expect(Math.abs(d)).toBeLessThanOrEqual(3);
      }
    }
    expect(toHsv(withHue("#2f6bff", 0))[0]).toBe(0);
    expect(toHsv(withHue("#808080", 120))[0]).toBe(120);
  });

  it("recent_colours_keep_newest_first_without_repeats", () => {
    const store = new Map<string, string>();
    Object.defineProperty(globalThis, "localStorage", {
      configurable: true,
      value: {
        getItem: (k: string) => store.get(k) ?? null,
        setItem: (k: string, v: string) => void store.set(k, v),
      },
    });
    for (const c of ["#111111", "#222222", "#111111"]) rememberColor(c);
    expect(recentColors()).toEqual(["#111111", "#222222"]);
    for (let i = 0; i < 12; i++)
      rememberColor(`#0000${i.toString(16).padStart(2, "0")}`);
    expect(recentColors().length).toBe(8);
  });
});

describe("transparency", () => {
  beforeEach(() => undefined);

  it("translucent_body_keeps_eyes_and_items_opaque", () => {
    const cells = spriteOf({
      shape: "blob",
      accessory: null,
      color: "#00e5ff",
      alpha: 40,
      eyes: "dot",
      worn: { head: { item: "pom", a: 60 } },
    });
    const alphas = new Set(cells.map((c) => c.a ?? 1));
    expect(alphas).toEqual(new Set([0.4, 1, 0.6]));
    // eyes are drawn over the body at full strength
    expect(cells.some((c) => c.fill === "#2b2620" && c.a === undefined)).toBe(
      true,
    );
  });
});
