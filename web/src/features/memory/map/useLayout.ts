import { useEffect, useState } from "react";
import { run, seed } from "./layout";
import type { LayoutJob, LayoutStep } from "./layout.worker";

const SAVED = "memory-map-places";

/** Last time's places, by note id (a per-viewer convenience: may be empty). */
export function savedPlaces(): [number, number, number][] {
  try {
    const raw = localStorage.getItem(SAVED);
    const all: unknown = raw ? JSON.parse(raw) : [];
    return Array.isArray(all) ? (all as [number, number, number][]) : [];
  } catch {
    return [];
  }
}

function keep(ids: number[], xy: Float32Array) {
  try {
    const all = ids.map((id, i) => [
      id,
      Math.round(xy[i * 2] ?? 0),
      Math.round(xy[i * 2 + 1] ?? 0),
    ]);
    localStorage.setItem(SAVED, JSON.stringify(all));
  } catch {
    // no storage here: the next opening lays out from scratch
  }
}

function inline(job: LayoutJob): Float32Array {
  const l = seed(
    job.ids,
    job.groups,
    new Map(job.saved.map(([id, x, y]) => [id, [x, y]])),
  );
  run(l, job.springs, job.ticks);
  const xy = new Float32Array(job.ids.length * 2);
  for (let i = 0; i < job.ids.length; i++) {
    xy[i * 2] = l.x[i] ?? 0;
    xy[i * 2 + 1] = l.y[i] ?? 0;
  }
  return xy;
}

/**
 * The places of the map's points: worked out in a Web Worker and handed over
 * every few steps while they settle (the page keeps drawing at full speed);
 * without workers (tests) on this thread at once.
 */
export function useLayout(job: LayoutJob | null): Float32Array | null {
  const [xy, setXy] = useState<Float32Array | null>(null);
  useEffect(() => {
    if (!job) return;
    if (typeof Worker === "undefined") {
      setXy(inline(job));
      return;
    }
    const w = new Worker(new URL("./layout.worker.ts", import.meta.url), {
      type: "module",
    });
    w.onmessage = (e: MessageEvent<LayoutStep>) => {
      setXy(e.data.xy);
      if (e.data.done) keep(job.ids, e.data.xy);
    };
    w.postMessage(job);
    return () => w.terminate();
  }, [job]);
  return xy;
}
