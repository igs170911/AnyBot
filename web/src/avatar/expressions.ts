/** Eye and mouth styles. Art is drawn for the left eye; the right one is its mirror. */
import { type Grid, key } from "./grid";

type EyeArt = {
  /** Rows of the left eye, and its left column (cells from the body's left edge). */
  rows: string[];
  x: number;
  /** First row, relative to the eye row. */
  y: number;
  /** Explicit right eye (wink); otherwise the mirror of the left. */
  right?: { rows: string[]; x: number; y: number };
};

export const EYE_ART: Record<string, EyeArt> = {
  dot: { rows: ["k", "k"], x: 5, y: 0 },
  wide: { rows: ["kw", "kk"], x: 4, y: 0 },
  happy: { rows: [".k.", "k.k"], x: 4, y: 0 },
  star: { rows: [".y.", "yyy", ".y."], x: 4, y: -1 },
  heart: { rows: ["r.r", "rrr", ".r."], x: 4, y: -1 },
  cool: { rows: ["kkk", ".k."], x: 4, y: 0 },
  sleepy: { rows: ["kkk"], x: 4, y: 1 },
  cry: { rows: ["k", "b", "b"], x: 5, y: 0 },
  wink: {
    rows: [".k.", "k.k"],
    x: 4,
    y: 0,
    right: { rows: ["k", "k"], x: 10, y: 0 },
  },
  x: { rows: ["k.k", ".k.", "k.k"], x: 4, y: -1 },
  spiral: { rows: ["kkk", "k.k", "kk."], x: 4, y: -1 },
};

/** Mouth rows, always an even number of columns so they sit in the middle. */
export const MOUTH_ART: Record<string, string[]> = {
  none: [],
  smile: ["k....k", ".kkkk."],
  open: ["kkkk", "krrk", ".kk."],
  cat: ["k.kk.k", ".k..k."],
  tongue: ["kkkk", "..rr"],
  flat: ["kkkk"],
  grin: ["kkkkkk", "kwwwwk", ".kkkk."],
  o: [".kk.", "k..k", ".kk."],
};

export function labelOf(kind: "eyes" | "mouth", id: string): string {
  return (kind === "eyes" ? EYE_LABEL : MOUTH_LABEL)[id] ?? id;
}
export const EYE_LABEL: Record<string, string> = {
  dot: "圓點",
  wide: "大眼",
  happy: "瞇瞇",
  star: "星星",
  heart: "愛心",
  cool: "酷",
  sleepy: "想睡",
  cry: "哭哭",
  wink: "眨眼",
  x: "叉叉",
  spiral: "暈",
};
export const MOUTH_LABEL: Record<string, string> = {
  none: "不畫",
  smile: "微笑",
  open: "開口",
  cat: "貓嘴",
  tongue: "吐舌",
  flat: "一字",
  grin: "露齒",
  o: "喔",
};

const INK: Record<string, string> = {
  w: "#ffffff",
  y: "#ffd23f",
  r: "#ff4d6d",
  b: "#7fc8ff",
};

function paint(
  g: Grid,
  rows: string[],
  x0: number,
  y0: number,
  ink: string,
  flip = false,
) {
  rows.forEach((row, r) => {
    [...row].forEach((ch, c) => {
      if (ch === ".") return;
      const x = flip ? x0 - c : x0 + c;
      g.set(key(x, y0 + r), ch === "k" ? ink : (INK[ch] ?? ink));
    });
  });
}

/** Draw a styled pair of eyes; `ox` is the body's left edge, `ey` the eye row. */
export function drawStyledEyes(
  g: Grid,
  style: string,
  ox: number,
  ey: number,
  ink: string,
) {
  const a = EYE_ART[style] ?? EYE_ART.dot;
  if (!a) return;
  paint(g, a.rows, ox + a.x, ey + a.y, ink);
  if (a.right) {
    paint(g, a.right.rows, ox + a.right.x, ey + a.right.y, ink);
    return;
  }
  // mirror about the body's centre line (x = 7.5)
  paint(g, a.rows, ox + 15 - a.x, ey + a.y, ink, true);
}

export function drawMouth(
  g: Grid,
  style: string,
  ox: number,
  ey: number,
  ink: string,
) {
  const rows = MOUTH_ART[style] ?? [];
  const w = rows[0]?.length ?? 0;
  paint(g, rows, ox + 8 - Math.ceil(w / 2), ey + 3, ink);
}
