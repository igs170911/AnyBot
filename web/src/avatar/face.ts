/** A Bot's face as the server stores it: layered, with the first version's fields kept. */
import { ITEMS, LEGACY_SLOT, SLOT_ITEMS, SLOTS, type Slot } from "./items";

export const PATTERNS = [
  "none",
  "stripes",
  "camo",
  "check",
  "gradient",
  "holo",
  "drip",
  "sticker",
] as const;
export type PatternKind = (typeof PATTERNS)[number];

export const EYES = [
  "dot",
  "wide",
  "happy",
  "star",
  "heart",
  "cool",
  "sleepy",
  "cry",
  "wink",
  "x",
  "spiral",
] as const;
export const MOUTHS = [
  "none",
  "smile",
  "open",
  "cat",
  "tongue",
  "flat",
  "grin",
  "o",
] as const;

export const SHAPE_IDS = [
  "squircle",
  "blob",
  "gem",
  "cloud",
  "hex",
  "capsule",
  "egg",
  "ghost",
  "cat",
  "mushroom",
  "onigiri",
  "slime",
] as const;

/** States a face can have its own expression for (the editor lists the first six). */
export const EXPR_STATES = [
  "idle",
  "think",
  "type",
  "wait",
  "done",
  "fail",
] as const;
export type ExprState = (typeof EXPR_STATES)[number];

export type Worn = {
  item: string;
  c1?: string;
  c2?: string;
  /** Opacity in percent, 5..100; missing means 100. */
  a?: number;
  hide?: boolean;
};
export type Expr = { eyes?: string; mouth?: string };

export type FaceData = {
  shape: string;
  /** The first version's one accessory; layered faces keep it null. */
  accessory: string | null;
  color: string;
  alpha?: number;
  pattern?: { kind: string; color?: string };
  eyes?: string;
  mouth?: string;
  /** Blush colour; missing or null means none. */
  blush?: string | null;
  expr?: Partial<Record<string, Expr>>;
  worn?: Partial<Record<Slot, Worn>>;
};

const HEX = /^#[0-9a-f]{6}$/;
const isHex = (v: unknown): v is string =>
  typeof v === "string" && HEX.test(v.toLowerCase());

/** What a face wears, old accessories included (they sit in a slot now). */
export function wornOf(face: FaceData): Partial<Record<Slot, Worn>> {
  if (face.worn) return face.worn;
  const slot = face.accessory ? LEGACY_SLOT[face.accessory] : undefined;
  return slot && face.accessory ? { [slot]: { item: face.accessory } } : {};
}

/** The face with its worn items set explicitly (old accessory moved into `worn`). */
export function layered(face: FaceData): FaceData {
  return { ...face, accessory: null, worn: wornOf(face) };
}

export const wornCount = (face: FaceData): number =>
  Object.keys(wornOf(face)).length;

const pickOf = <T extends string>(
  list: readonly T[],
  v: unknown,
): T | undefined => list.find((x) => x === v);

function cleanWorn(raw: unknown): FaceData["worn"] | undefined {
  if (typeof raw !== "object" || raw === null) return undefined;
  const out: Partial<Record<Slot, Worn>> = {};
  for (const slot of SLOTS) {
    const w = (raw as Record<string, unknown>)[slot];
    if (typeof w !== "object" || w === null) continue;
    const r = w as Record<string, unknown>;
    const item = SLOT_ITEMS[slot].find((i) => i === r.item);
    if (!item) continue;
    const o: Worn = { item };
    if (isHex(r.c1)) o.c1 = r.c1.toLowerCase();
    if (isHex(r.c2)) o.c2 = r.c2.toLowerCase();
    if (typeof r.a === "number" && r.a >= 5 && r.a < 100) o.a = Math.round(r.a);
    if (r.hide === true) o.hide = true;
    out[slot] = o;
  }
  return out;
}

function cleanExpr(raw: unknown): FaceData["expr"] | undefined {
  if (typeof raw !== "object" || raw === null) return undefined;
  const out: Record<string, Expr> = {};
  for (const [state, e] of Object.entries(raw)) {
    if (typeof e !== "object" || e === null) continue;
    const eyes = pickOf(EYES, (e as Expr).eyes);
    const mouth = pickOf(MOUTHS, (e as Expr).mouth);
    if (eyes || mouth)
      out[state] = { ...(eyes && { eyes }), ...(mouth && { mouth }) };
  }
  return out;
}

/**
 * Make any object into a face in canonical key order, dropping what is not
 * valid. `null` if there is no usable shape and colour.
 */
export function normalizeFace(raw: unknown): FaceData | null {
  if (typeof raw !== "object" || raw === null) return null;
  const r = raw as Record<string, unknown>;
  const shape = pickOf(SHAPE_IDS, r.shape);
  if (!shape || !isHex(r.color)) return null;
  const accessory = ITEMS.find((i) => i.legacy && i.id === r.accessory)?.id;
  const f: FaceData = {
    shape,
    accessory: accessory ?? null,
    color: r.color.toLowerCase(),
  };
  if (typeof r.alpha === "number" && r.alpha >= 5 && r.alpha < 100)
    f.alpha = Math.round(r.alpha);
  const p = r.pattern as { kind?: unknown; color?: unknown } | undefined;
  const kind = pickOf(PATTERNS, p?.kind);
  if (kind && kind !== "none") {
    f.pattern = { kind };
    if (isHex(p?.color)) f.pattern.color = p.color.toLowerCase();
  }
  const eyes = pickOf(EYES, r.eyes);
  if (eyes) f.eyes = eyes;
  const mouth = pickOf(MOUTHS, r.mouth);
  if (mouth) f.mouth = mouth;
  if (isHex(r.blush)) f.blush = r.blush.toLowerCase();
  const expr = cleanExpr(r.expr);
  if (expr && Object.keys(expr).length > 0) f.expr = expr;
  const worn = cleanWorn(r.worn);
  if (worn) f.worn = worn;
  return f;
}

export function sameFace(a: FaceData, b: FaceData): boolean {
  return JSON.stringify(normalizeFace(a)) === JSON.stringify(normalizeFace(b));
}

const PREFIX = "ab1:";

function b64(bytes: Uint8Array): string {
  let s = "";
  for (const b of bytes) s += String.fromCharCode(b);
  return btoa(s).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
}

function unb64(text: string): Uint8Array {
  const s = atob(text.replace(/-/g, "+").replace(/_/g, "/"));
  return Uint8Array.from(s, (c) => c.charCodeAt(0));
}

/** A face as one copy-paste string; `decodeFace(encodeFace(f))` equals the normalised `f`. */
export function encodeFace(face: FaceData): string {
  const f = normalizeFace(face) ?? face;
  return PREFIX + b64(new TextEncoder().encode(JSON.stringify(f)));
}

/** The face in a code, or `null` when the text is not a valid face code. */
export function decodeFace(code: string): FaceData | null {
  const t = code.trim();
  if (!t.startsWith(PREFIX)) return null;
  try {
    const json = new TextDecoder().decode(unb64(t.slice(PREFIX.length)));
    return normalizeFace(JSON.parse(json));
  } catch {
    return null;
  }
}
