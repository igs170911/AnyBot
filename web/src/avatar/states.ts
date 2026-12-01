import { type Grid, type Pt, put, range, rect } from "./grid";
import { BL, DK, GR, WH, YEL } from "./palette";

export const STATES = [
  "idle",
  "think",
  "read",
  "web",
  "shell",
  "screen",
  "wait",
  "stuck",
  "done",
  "fail",
  "sleep",
  "type",
] as const;
export type State = (typeof STATES)[number];

type EyeKind =
  | "open"
  | "up"
  | "down"
  | "right"
  | "line"
  | "happy"
  | "x"
  | "big"
  | "spiral";

export const EYE_KIND: Record<State, EyeKind> = {
  idle: "open",
  think: "up",
  read: "down",
  web: "right",
  shell: "down",
  screen: "right",
  wait: "big",
  stuck: "spiral",
  done: "happy",
  fail: "x",
  sleep: "line",
  type: "down",
};

/** Eye pixels relative to the eye anchor, as [dx, dy, colour role]. */
function eyePixels(kind: EyeKind): [number, number, "ink" | "pupil"][] {
  switch (kind) {
    case "open":
      return [
        [0, 0, "ink"],
        [0, 1, "ink"],
      ];
    case "up":
      return [
        [-1, -1, "ink"],
        [-1, 0, "ink"],
      ];
    case "down":
      return [
        [0, 1, "ink"],
        [0, 2, "ink"],
      ];
    case "right":
      return [
        [1, 0, "ink"],
        [1, 1, "ink"],
      ];
    case "line":
      return [
        [-1, 1, "ink"],
        [0, 1, "ink"],
      ];
    case "happy":
      return [
        [-1, 1, "ink"],
        [0, 0, "ink"],
        [1, 1, "ink"],
      ];
    case "x":
      return [
        [-1, 0, "ink"],
        [1, 0, "ink"],
        [0, 1, "ink"],
        [-1, 2, "ink"],
        [1, 2, "ink"],
      ];
    case "big":
      return [
        [0, 0, "ink"],
        [1, 0, "ink"],
        [0, 1, "ink"],
        [1, 1, "pupil"],
      ];
    case "spiral":
      return [
        [-1, 0, "ink"],
        [0, 0, "ink"],
        [1, 0, "ink"],
        [1, 1, "ink"],
        [-1, 1, "ink"],
        [-1, 2, "ink"],
        [0, 2, "ink"],
        [1, 2, "ink"],
      ];
  }
}

export function drawEyes(
  g: Grid,
  state: State,
  ex: number[],
  X0: number,
  Y: number,
  ink: string,
) {
  const pupil = ink === WH ? DK : WH;
  for (const e of ex) {
    for (const [dx, dy, role] of eyePixels(EYE_KIND[state])) {
      put(g, [[X0 + e + dx, Y + dy]], role === "ink" ? ink : pupil);
    }
  }
}

const pts = (a: Pt[]) => a;

/** Draw the props around the bot for a state. `r` is the right edge of the body. */
export function drawState(
  g: Grid,
  state: State,
  ox: number,
  oy: number,
  r: number,
) {
  switch (state) {
    case "think":
      put(
        g,
        pts([
          [r, oy + 1],
          [r + 2, oy - 1],
          [r + 3, oy - 1],
          [r + 2, oy - 2],
          [r + 3, oy - 2],
        ]),
        GR,
      );
      break;
    case "wait":
      put(
        g,
        pts([
          [r + 1, oy - 4],
          [r + 1, oy - 3],
          [r + 1, oy - 2],
          [r + 1, oy],
        ]),
        YEL,
      );
      break;
    case "stuck":
      put(
        g,
        pts([
          [r, oy - 4],
          [r + 1, oy - 5],
          [r + 2, oy - 5],
          [r + 3, oy - 4],
          [r + 3, oy - 3],
          [r + 2, oy - 2],
          [r + 1, oy - 1],
          [r + 1, oy + 1],
        ]),
        YEL,
      );
      put(
        g,
        pts([
          [ox, oy + 5],
          [ox, oy + 6],
          [ox - 1, oy + 7],
        ]),
        BL,
      );
      break;
    case "done":
      put(
        g,
        pts([
          [r + 1, oy - 2],
          [r + 3, oy - 4],
          [r + 3, oy],
          [r + 5, oy - 2],
          [r + 3, oy - 2],
          [ox - 2, oy - 3],
        ]),
        YEL,
      );
      break;
    case "fail":
      put(
        g,
        pts([
          [r, oy + 3],
          [r, oy + 4],
          [r - 1, oy + 5],
        ]),
        BL,
      );
      break;
    case "sleep":
      put(
        g,
        pts([
          [r, oy - 2],
          [r + 1, oy - 2],
          [r + 2, oy - 2],
          [r + 1, oy - 1],
          [r, oy],
          [r + 1, oy],
          [r + 2, oy],
          [r + 4, oy - 5],
          [r + 5, oy - 5],
          [r + 5, oy - 4],
          [r + 4, oy - 3],
          [r + 5, oy - 3],
        ]),
        GR,
      );
      break;
    case "read":
      put(g, rect(range(ox + 3, ox + 13), range(oy + 13, oy + 17)), "#f4f0e6");
      put(
        g,
        range(ox + 4, ox + 12)
          .filter((_, i) => i % 2 === 0)
          .map((x) => [x, oy + 14] as const),
        "#999",
      );
      put(
        g,
        range(ox + 4, ox + 10)
          .filter((_, i) => i % 2 === 0)
          .map((x) => [x, oy + 16] as const),
        "#999",
      );
      break;
    case "web":
      put(
        g,
        pts([
          [r + 1, oy + 5],
          [r + 2, oy + 5],
          [r + 3, oy + 5],
          [r, oy + 6],
          [r + 4, oy + 6],
          [r, oy + 7],
          [r + 4, oy + 7],
          [r + 1, oy + 8],
          [r + 2, oy + 8],
          [r + 3, oy + 8],
          [r + 4, oy + 9],
          [r + 5, oy + 10],
          [r + 6, oy + 11],
        ]),
        "#e8e8e8",
      );
      put(
        g,
        pts([
          [r + 1, oy + 6],
          [r + 2, oy + 6],
        ]),
        BL,
      );
      break;
    case "shell":
      put(g, rect(range(r - 2, r + 7), range(oy + 8, oy + 15)), "#111");
      put(
        g,
        pts([
          [r - 1, oy + 9],
          [r, oy + 10],
          [r - 1, oy + 11],
        ]),
        "#4fe36a",
      );
      put(
        g,
        pts([
          [r + 1, oy + 12],
          [r + 2, oy + 12],
          [r + 3, oy + 12],
        ]),
        "#4fe36a",
      );
      break;
    case "screen":
      put(
        g,
        pts([
          [r, oy + 8],
          [r, oy + 9],
          [r + 1, oy + 9],
          [r, oy + 10],
          [r + 1, oy + 10],
          [r + 2, oy + 10],
          [r, oy + 11],
          [r + 1, oy + 11],
          [r + 2, oy + 11],
          [r + 3, oy + 11],
          [r, oy + 12],
          [r + 2, oy + 12],
          [r + 3, oy + 13],
        ]),
        WH,
      );
      break;
    case "type":
      put(
        g,
        range(ox + 1, ox + 15).map((x) => [x, oy + 17] as const),
        "#888",
      );
      put(
        g,
        range(ox + 2, ox + 14)
          .filter((_, i) => i % 2 === 0)
          .map((x) => [x, oy + 16] as const),
        "#bbb",
      );
      break;
    default:
      break;
  }
}
