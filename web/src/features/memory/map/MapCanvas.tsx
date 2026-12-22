import { type KeyboardEvent, useEffect, useRef, useState } from "react";
import { isEnter, isEscape } from "../../../lib/ime";
import { ZoomBar } from "../../../ui/ZoomBar";
import { draw, pointAt, type Scene, spotAt } from "./draw";
import { useMapView } from "./useMapView";
import { centre, fitSpots, type Size, type View, zoomAt } from "./view";

const ARROWS: Record<string, [number, number]> = {
  ArrowLeft: [-1, 0],
  ArrowRight: [1, 0],
  ArrowUp: [0, -1],
  ArrowDown: [0, 1],
};
/** How far an arrow key moves the map when no note is open. */
const STEP = 80;
/** A note opened is at least this close to the edge of what can be seen… */
const EDGE = 48;
/** …and at least this big, so its name and its neighbours' can be read. */
const READABLE = 0.8;

/** What the panel hides (memory.css `.mem-map-side`): its width, or its share of the height. */
const COVER_W = 340;
const COVER_H = 0.48;

/** The shown note nearest to a place of the map, or -1. */
function nearest(s: Scene, x: number, y: number): number {
  const d = (i: number) =>
    Math.hypot((s.xy[i * 2] ?? 0) - x, (s.xy[i * 2 + 1] ?? 0) - y);
  return s.points.reduce(
    (best, p, i) => (p.shown && (best < 0 || d(i) < d(best)) ? i : best),
    -1,
  );
}

/** The nearest shown note from `from` in a direction, or -1. */
export function nextPoint(s: Scene, from: number, dir: [number, number]) {
  const [x, y] = [s.xy[from * 2] ?? 0, s.xy[from * 2 + 1] ?? 0];
  let best = -1;
  let bestCost = Number.POSITIVE_INFINITY;
  s.points.forEach((p, i) => {
    if (!p.shown || i === from) return;
    const dx = (s.xy[i * 2] ?? 0) - x;
    const dy = (s.xy[i * 2 + 1] ?? 0) - y;
    const ahead = dx * dir[0] + dy * dir[1];
    const aside = Math.abs(dx * dir[1]) + Math.abs(dy * dir[0]);
    if (ahead <= 0 || aside > ahead * 2) return;
    const cost = ahead + aside * 2;
    if (cost < bestCost) {
      best = i;
      bestCost = cost;
    }
  });
  return best;
}

/**
 * The memory map's drawing (FR-mem-35～39): drag to move, wheel or pinch to
 * zoom, press a note to open it beside the map, press a group to look closer.
 * With the keyboard: arrows go from note to note, ＋ － 0 zoom, Esc closes.
 */
export function MapCanvas({
  scene,
  label,
  onSelect,
  start,
  onLeave,
  refit,
  cover,
}: {
  scene: Scene;
  /** What the picture is, for screen readers. */
  label: string;
  /** A note pressed, by point index; -1: the open one is let go. */
  onSelect: (i: number) => void;
  /** Where to look first; without it, at everything. */
  start?: View;
  /** Told the last view when it changes, to come back to. */
  onLeave: (v: View) => void;
  /** Look at everything again when this changes. */
  refit: string;
  /** The side the panel hides, if one is open. */
  cover: "right" | "bottom" | null;
}) {
  const ref = useRef<HTMLCanvasElement>(null);
  const [hover, setHover] = useState(-1);
  const sceneRef = useRef(scene);
  sceneRef.current = scene;
  const m = useMapView(ref, (at) => {
    const i = pointAt(scene, m.view, at.x, at.y);
    if (i >= 0) return onSelect(i);
    if (scene.sel >= 0) return onSelect(-1);
    const spot = scene.spots[spotAt(scene, m.view, at.x, at.y)];
    if (spot) m.glide(fitSpots([spot], free));
  });
  const free: Size = {
    w: Math.max(80, m.size.w - (cover === "right" ? COVER_W : 0)),
    h: m.size.h * (cover === "bottom" ? 1 - COVER_H : 1),
  };
  const freeRef = useRef(free);
  freeRef.current = free;
  const { set, glide, now } = m;
  const whole = () => {
    const s = sceneRef.current;
    // with notes lit up, the groups they are in
    const on = s.spots.filter(
      (g) =>
        g.shown &&
        (s.lit.size === 0 ||
          g.members.some((i) => s.lit.has(s.points[i]?.id ?? -1))),
    );
    return fitSpots(on, freeRef.current);
  };
  const wholeRef = useRef(whole);
  wholeRef.current = whole;
  const ready = m.size.w > 0;
  const fitted = useRef<string | null>(null);
  useEffect(() => {
    if (!ready || fitted.current === refit) return;
    if (fitted.current === null) set(start ?? wholeRef.current());
    else glide(wholeRef.current());
    fitted.current = refit;
  }, [ready, refit, start, set, glide]);
  // a note opened from a list or by a key comes into sight, not under the panel
  const { sel, xy } = scene;
  useEffect(() => {
    if (!ready || sel < 0) return;
    const v = now.current;
    const [x, y] = [xy[sel * 2] ?? 0, xy[sel * 2 + 1] ?? 0];
    const [sx, sy] = [x * v.k + v.tx, y * v.k + v.ty];
    const { w, h } = freeRef.current;
    const seen = sx > EDGE && sx < w - EDGE && sy > EDGE && sy < h - EDGE;
    if (!seen || v.k < READABLE) glide(centre(v, x, y, { w, h }, READABLE));
  }, [ready, sel, xy, glide, now]);
  const leave = useRef(onLeave);
  leave.current = onLeave;
  useEffect(() => {
    const keep = () => leave.current(now.current);
    window.addEventListener("pagehide", keep);
    return () => {
      window.removeEventListener("pagehide", keep);
      keep();
    };
  }, [now]);
  useEffect(() => {
    const c = ref.current;
    if (!c) return;
    const id = requestAnimationFrame(() => draw(c, scene, m.view, hover));
    return () => cancelAnimationFrame(id);
  });
  const zoom = (f: number) =>
    glide(zoomAt(m.view, m.view.k * f, free.w / 2, free.h / 2));
  const onKeyDown = (e: KeyboardEvent) => {
    const dir = ARROWS[e.key];
    if (dir && sel >= 0) {
      const next = nextPoint(scene, sel, dir);
      if (next >= 0) onSelect(next);
    } else if (dir) {
      const { k, tx, ty } = m.view;
      set({ k, tx: tx - dir[0] * STEP, ty: ty - dir[1] * STEP });
    } else if (e.key === "+" || e.key === "=") zoom(1.25);
    else if (e.key === "-") zoom(0.8);
    else if (e.key === "0") glide(whole());
    else if (isEnter(e) && sel < 0) {
      const w = (at: number, t: number) => (at - t) / m.view.k;
      const near = nearest(
        scene,
        w(free.w / 2, m.view.tx),
        w(free.h / 2, m.view.ty),
      );
      if (near >= 0) onSelect(near);
    } else if (isEscape(e) && sel >= 0) onSelect(-1);
    else return;
    e.preventDefault();
  };
  return (
    <>
      <canvas
        ref={ref}
        className="mem-map-canvas"
        style={{
          cursor: m.grabbing ? "grabbing" : hover >= 0 ? "pointer" : "grab",
        }}
        tabIndex={0}
        aria-label={label}
        data-points={scene.points.filter((p) => p.shown).length}
        data-lit={scene.lit.size}
        data-zoom={Math.round(m.view.k * 100)}
        {...m.pointer}
        onPointerMove={(e) => {
          m.pointer.onPointerMove(e);
          if (e.pointerType === "touch") return;
          const at = m.local(e);
          setHover(pointAt(scene, m.view, at.x, at.y));
        }}
        onPointerLeave={() => setHover(-1)}
        onKeyDown={onKeyDown}
      />
      <div className="mem-map-zoom">
        <ZoomBar z={m.view.k} zoom={zoom} fit={() => glide(whole())} />
      </div>
    </>
  );
}
