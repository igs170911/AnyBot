/** A sparse pixel grid; later writes win, like the mockup generator. */
export type Grid = Map<string, string>;
export type Pt = readonly [number, number];

export const key = (x: number, y: number) => `${x},${y}`;

export function put(g: Grid, pts: readonly Pt[], c: string) {
  for (const [x, y] of pts) g.set(key(x, y), c);
}

export function range(a: number, b: number): number[] {
  const r: number[] = [];
  for (let i = a; i < b; i++) r.push(i);
  return r;
}

export function rect(xs: readonly number[], ys: readonly number[]): Pt[] {
  return xs.flatMap((x) => ys.map((y) => [x, y] as const));
}
