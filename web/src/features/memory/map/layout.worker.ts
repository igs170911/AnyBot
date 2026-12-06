/// <reference lib="webworker" />
import { run, type Spring, seed } from "./layout";

/** What the map page sends: the points, their groups, last time's places and the lines. */
export type LayoutJob = {
  ids: number[];
  groups: number[];
  saved: [number, number, number][];
  springs: Spring[];
  ticks: number;
};

/** What comes back, many times while it settles: places as x, y, x, y… */
export type LayoutStep = { xy: Float32Array; done: boolean };

self.onmessage = (e: MessageEvent<LayoutJob>) => {
  const j = e.data;
  const saved = new Map<number, [number, number]>(
    j.saved.map(([id, x, y]) => [id, [x, y]]),
  );
  const l = seed(j.ids, j.groups, saved);
  run(l, j.springs, j.ticks, (now, done) => {
    const xy = new Float32Array(now.x.length * 2);
    for (let i = 0; i < now.x.length; i++) {
      xy[i * 2] = now.x[i] ?? 0;
      xy[i * 2 + 1] = now.y[i] ?? 0;
    }
    self.postMessage({ xy, done } satisfies LayoutStep);
  });
};
