import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { ALL_COLORS } from "./colors";
import {
  decodeFace,
  encodeFace,
  type FaceData,
  normalizeFace,
  wornOf,
} from "./face";
import { type Category, FACE_COLORS, randomFace, sameFace } from "./faces";
import { ITEMS, SLOT_ITEMS } from "./items";
import { SHAPES } from "./pix";

const old: FaceData = { shape: "cat", accessory: null, color: "#f2c14e" };

describe("randomFace", () => {
  it("random_face_is_valid_and_different", () => {
    let face = old;
    for (let i = 0; i < 50; i++) {
      const next = randomFace(face);
      expect(sameFace(next, face)).toBe(false);
      expect(SHAPES.some((s) => s === next.shape)).toBe(true);
      expect([...FACE_COLORS, ...ALL_COLORS]).toContain(next.color);
      expect(normalizeFace(next)).toEqual(next);
      face = next;
    }
  });

  it("random_face_respects_locks", () => {
    const base: FaceData = normalizeFace({
      shape: "ghost",
      color: "#ff2fb9",
      accessory: null,
      alpha: 60,
      pattern: { kind: "camo" },
      eyes: "star",
      mouth: "grin",
      blush: "#ff9fb2",
      worn: { head: { item: "capback" }, hand: { item: "skate" } },
    }) as FaceData;
    const keeps: Record<Category, (f: FaceData) => unknown> = {
      shape: (f) => f.shape,
      color: (f) => [f.color, f.alpha],
      pattern: (f) => f.pattern,
      expr: (f) => [f.eyes, f.mouth, f.blush],
      wear: (f) => wornOf(f),
    };
    for (const cat of Object.keys(keeps) as Category[]) {
      let n = 0;
      for (let i = 0; i < 30; i++) {
        const next = randomFace(base, Math.random, new Set([cat]));
        expect(keeps[cat](next)).toEqual(keeps[cat](base));
        if (!sameFace(next, base)) n++;
      }
      expect(n).toBeGreaterThan(20);
    }
    const all = new Set(Object.keys(keeps) as Category[]);
    expect(randomFace(base, Math.random, all)).toBe(base);
  });
});

describe("face code", () => {
  const rich: FaceData = {
    shape: "gem",
    accessory: null,
    color: "#7fc8ff",
    alpha: 55,
    pattern: { kind: "drip", color: "#ff2fb9" },
    eyes: "heart",
    mouth: "tongue",
    blush: "#ff9fb2",
    expr: { think: { eyes: "spiral" }, done: { mouth: "open" } },
    worn: {
      head: { item: "pom", c1: "#ff2fb9", a: 80 },
      face: { item: "shades", hide: true },
      neck: { item: "chain" },
      hand: { item: "boba", c1: "#c8a27a", c2: "#111111" },
      back: { item: "wings" },
    },
  };

  it("face_code_round_trips", () => {
    for (const f of [old, rich, randomFace(rich), randomFace(old)]) {
      const code = encodeFace(f);
      expect(code.startsWith("ab1:")).toBe(true);
      expect(decodeFace(code)).toEqual(normalizeFace(f));
      expect(encodeFace(decodeFace(code) as FaceData)).toBe(code);
    }
  });

  it("face_code_survives_spaces_and_refuses_junk", () => {
    expect(decodeFace(`  ${encodeFace(rich)}\n`)).toEqual(rich);
    for (const bad of ["", "hello", "ab1:", "ab1:!!!", "ab1:e30"]) {
      expect(decodeFace(bad)).toBeNull();
    }
  });

  it("normalize_drops_unknown_things", () => {
    const f = normalizeFace({
      ...rich,
      eyes: "laser",
      worn: { head: { item: "skate" }, back: { item: "wings", c1: "red" } },
    });
    expect(f?.eyes).toBeUndefined();
    expect(f?.worn).toEqual({ back: { item: "wings" } });
  });
});

describe("items", () => {
  it("item_art_rows_have_equal_width", () => {
    for (const it of ITEMS.filter((i) => i.art)) {
      const w = it.art?.[0]?.length;
      for (const row of it.art ?? []) expect(row.length, it.id).toBe(w);
      expect(/^[#=+\-wkgyrb.]+$/.test((it.art ?? []).join("")), it.id).toBe(
        true,
      );
    }
  });

  it("server_knows_every_item", () => {
    const rust = readFileSync("../crates/core/src/face.rs", "utf8");
    for (const [slot, ids] of Object.entries(SLOT_ITEMS)) {
      const block = rust.slice(rust.indexOf(`"${slot}",`));
      const end = block.indexOf("]");
      for (const id of ids)
        expect(block.slice(0, end + 1), id).toContain(`"${id}"`);
    }
  });
});
