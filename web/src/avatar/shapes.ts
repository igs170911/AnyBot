/** Pixel bot bodies: 16x16 masks, ported from the approved mockup generator. */

export const SHAPES = [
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
export type Shape = (typeof SHAPES)[number];

export const SIZE = 16;
/** Row of the eyes for shapes whose face sits off the default. */
export const EYE_Y: Partial<Record<Shape, number>> = {
  mushroom: 10,
  onigiri: 9,
  cat: 8,
  ghost: 7,
  slime: 9,
};

const sq = (n: number) => n * n;

function inside(shape: Shape, x: number, y: number): boolean {
  const cx = x - 7.5;
  const cy = y - 8;
  switch (shape) {
    case "squircle":
      return (
        Math.abs(cx) <= 6.5 &&
        Math.abs(cy) <= 6 &&
        !(Math.abs(cx) > 5.5 && Math.abs(cy) > 5)
      );
    case "blob":
      return cx * cx + cy * cy <= 6.8 ** 2;
    case "gem":
      return (
        (cy >= -5 && cy <= -2 && Math.abs(cx) <= 4.5 + (cy + 5) * 0.7) ||
        (cy > -2 && cy <= 6.5 && Math.abs(cx) <= 6.6 - (cy + 2) * 0.95)
      );
    case "cloud":
      return (
        [
          [4.5, 9.5, 4],
          [10.5, 9.5, 4],
          [7.5, 6.5, 4.6],
          [7.5, 11, 4],
        ] as const
      ).some(([a, b, r]) => sq(x - a) + sq(y - b) <= r * r);
    case "hex":
      return Math.abs(cy) <= 6 && Math.abs(cx) <= 6.8 - Math.abs(cy) * 0.45;
    case "capsule":
      return (cx / 5) ** 4 + (cy / 7.2) ** 4 <= 1;
    case "egg":
      return sq(cx / 5.8) + sq((cy - 0.5) / (cy < 0 ? 7 : 6.2)) <= 1;
    case "ghost":
      return (
        (sq(x - 7.5) + sq(y - 7) <= 6.6 ** 2 && y <= 7) ||
        (x >= 1 && x <= 14 && y >= 7 && y <= 13) ||
        (y === 14 && x >= 1 && x <= 14 && Math.floor((x - 1) / 2) % 2 === 0)
      );
    case "cat":
      return (
        (Math.abs(cx) <= 6.5 &&
          y >= 4 &&
          y <= 14 &&
          !(Math.abs(cx) > 5.5 && (y === 4 || y === 14))) ||
        ((y === 1 || y === 2 || y === 3) &&
          ((Math.abs(x - 3) <= y - 1 && x <= 4) ||
            (Math.abs(x - 12) <= y - 1 && x >= 11)))
      );
    case "mushroom":
      return (
        (sq(cx / 7.6) + sq((y - 6) / 5.2) <= 1 && y <= 7) ||
        (Math.abs(cx) <= 4 &&
          y >= 8 &&
          y <= 14 &&
          !(Math.abs(cx) > 3 && y === 14))
      );
    case "onigiri":
      return (
        y >= 2 &&
        y <= 14 &&
        Math.abs(cx) <= Math.min(6.8, (y - 1) * 0.62 + 0.6) &&
        !(y === 14 && Math.abs(cx) > 5.8)
      );
    case "slime":
      return (
        (sq(cx / 7.4) + sq((cy - 1.5) / 6.2) <= 1 && y >= 3) ||
        (y === 14 && Math.abs(cx) <= 7)
      );
  }
}

/** Cells ("x,y" keys) covered by the body of a shape. */
export function bodyMask(shape: Shape): Set<string> {
  const m = new Set<string>();
  for (let y = 0; y < SIZE; y++) {
    for (let x = 0; x < SIZE; x++) {
      if (inside(shape, x, y)) m.add(`${x},${y}`);
    }
  }
  return m;
}
