import { type Grid, type Pt, put, range, rect } from "./grid";
import { DK, YEL } from "./palette";

export const ACCESSORIES = [
  "antenna",
  "tophat",
  "glasses",
  "bow",
  "leaf",
  "headphones",
  "crown",
  "beanie",
  "halo",
  "scarf",
  "flower",
  "horns",
  "cap",
] as const;
export type Accessory = (typeof ACCESSORIES)[number];

export type Frame = {
  /** Left edge of the sprite on the canvas. */
  ox: number;
  oy: number;
  /** Top row of the body, on the canvas. */
  top: number;
  /** Eye row on the canvas. */
  eyeY: number;
  body: Set<string>;
};

const line = (xs: number[], y: number): Pt[] => xs.map((x) => [x, y] as const);

/** Draw an accessory on top of the body. */
export function drawAccessory(g: Grid, acc: Accessory, f: Frame) {
  const { ox, oy, eyeY } = f;
  const T = f.top;
  const cx = ox + 7;
  switch (acc) {
    case "antenna":
      put(
        g,
        [
          [cx, T - 1],
          [cx, T - 2],
        ],
        "#888",
      );
      put(g, [[cx, T - 3]], "#e0567a");
      break;
    case "tophat":
      put(g, line(range(cx - 4, cx + 6), T), DK);
      put(g, rect(range(cx - 2, cx + 4), range(T - 4, T)), DK);
      put(g, line(range(cx - 2, cx + 4), T - 1), "#c06244");
      break;
    case "glasses":
      put(
        g,
        line(
          [3, 4, 5, 6, 9, 10, 11, 12].map((x) => ox + x),
          eyeY,
        ),
        DK,
      );
      put(
        g,
        [
          [ox + 7, eyeY],
          [ox + 8, eyeY],
        ],
        DK,
      );
      put(
        g,
        line(
          [4, 5, 10, 11].map((x) => ox + x),
          eyeY + 1,
        ),
        "#9fd3ff",
      );
      break;
    case "bow":
      put(
        g,
        [
          [cx + 3, T - 1],
          [cx + 4, T - 2],
          [cx + 4, T],
          [cx + 5, T - 1],
          [cx + 6, T - 2],
          [cx + 6, T],
          [cx + 6, T - 1],
        ],
        "#e0567a",
      );
      break;
    case "leaf":
      put(
        g,
        [
          [cx, T - 1],
          [cx + 1, T - 2],
          [cx + 2, T - 2],
          [cx + 2, T - 3],
          [cx + 3, T - 3],
        ],
        "#4a9a4a",
      );
      break;
    case "headphones":
      put(g, line(range(cx - 4, cx + 6), T - 1), "#333");
      put(
        g,
        [
          [cx - 5, T],
          [cx + 6, T],
        ],
        "#333",
      );
      put(
        g,
        rect(
          [ox, ox + 1],
          [6, 7, 8, 9].map((y) => oy + y),
        ),
        "#333",
      );
      put(
        g,
        rect(
          [ox + 14, ox + 15],
          [6, 7, 8, 9].map((y) => oy + y),
        ),
        "#333",
      );
      break;
    case "crown":
      put(g, line(range(cx - 3, cx + 5), T - 1), YEL);
      put(
        g,
        [
          [cx - 3, T - 2],
          [cx, T - 2],
          [cx + 1, T - 2],
          [cx + 4, T - 2],
          [cx - 3, T - 3],
          [cx + 4, T - 3],
          [cx, T - 3],
        ],
        YEL,
      );
      put(g, [[cx + 1, T - 1]], "#e0567a");
      break;
    case "beanie":
      put(g, rect(range(cx - 5, cx + 7), [T, T + 1]), "#3a6fd8");
      put(g, line(range(cx - 4, cx + 6), T - 1), "#3a6fd8");
      put(
        g,
        line(
          range(cx - 5, cx + 7).filter((_, i) => i % 2 === 0),
          T + 1,
        ),
        "#2c56ad",
      );
      put(
        g,
        [
          [cx, T - 2],
          [cx + 1, T - 2],
          [cx, T - 3],
          [cx + 1, T - 3],
        ],
        "#ffffff",
      );
      break;
    case "halo":
      put(
        g,
        [
          ...line(range(cx - 2, cx + 4), T - 3),
          [cx - 3, T - 2],
          [cx + 4, T - 2],
        ],
        YEL,
      );
      break;
    case "scarf":
      put(
        g,
        range(1, 15)
          .filter((x) => f.body.has(`${x},12`))
          .map((x) => [ox + x, oy + 12] as const),
        "#d04a5a",
      );
      put(
        g,
        [
          [ox + 11, oy + 13],
          [ox + 11, oy + 14],
          [ox + 12, oy + 15],
        ],
        "#d04a5a",
      );
      break;
    case "flower":
      put(
        g,
        [
          [cx + 4, T - 1],
          [cx + 6, T - 1],
          [cx + 5, T - 2],
          [cx + 5, T],
        ],
        "#ff9fb2",
      );
      put(g, [[cx + 5, T - 1]], YEL);
      break;
    case "horns":
      put(
        g,
        [
          [cx - 4, T],
          [cx - 4, T - 1],
          [cx - 5, T - 2],
          [cx + 5, T],
          [cx + 5, T - 1],
          [cx + 6, T - 2],
        ],
        "#f1e6d2",
      );
      break;
    case "cap":
      put(g, rect(range(cx - 5, cx + 6), [T, T + 1]), "#e0567a");
      put(g, line(range(cx - 4, cx + 5), T - 1), "#e0567a");
      put(g, line(range(cx + 5, cx + 9), T + 1), "#b8324f");
      break;
  }
}
