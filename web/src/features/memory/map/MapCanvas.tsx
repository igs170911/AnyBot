import type { PointerEvent } from "react";
import { useEffect, useRef, useState } from "react";

/** A point of the map, already laid out. */
export type MapPoint = {
  id: number;
  title: string;
  /** 0 person, 1 project, 2 topic, 3 journal. */
  group: number;
  r: number;
  /** Shown by the filters and the timeline. */
  shown: boolean;
};

/** Colours of the groups (FR-mem-35): orange, blue, green, grey. */
const GROUP_VARS = ["--accent-amber", "--blue", "--accent-moss", "--sub"];

type View = { k: number; tx: number; ty: number };

function colors(el: Element) {
  const s = getComputedStyle(el);
  const v = (name: string) => s.getPropertyValue(name).trim() || "gray";
  return {
    groups: GROUP_VARS.map(v),
    line: v("--sub"),
    ink: v("--ink"),
    paper: v("--paper"),
    acc: v("--acc"),
    font: `${v("--fs-caption") || "12px"} ${v("--font-ui") || "sans-serif"}`,
  };
}

type Props = {
  points: MapPoint[];
  /** x, y, x, y… by point index. */
  xy: Float32Array;
  /** Solid lines: explicit links, by point index. */
  links: [number, number][];
  /** Dashed lines: alike in meaning, by point index. */
  dashed: [number, number][];
  /** Points to light up (a search, or what a reply used); empty: none. */
  lit: Set<number>;
  onOpen: (id: number) => void;
  /** What the picture is, for screen readers. */
  label: string;
};

function drawLines(
  g: CanvasRenderingContext2D,
  pairs: [number, number][],
  xy: Float32Array,
  points: MapPoint[],
) {
  g.beginPath();
  for (const [a, b] of pairs) {
    if (!points[a]?.shown || !points[b]?.shown) continue;
    g.moveTo(xy[a * 2] ?? 0, xy[a * 2 + 1] ?? 0);
    g.lineTo(xy[b * 2] ?? 0, xy[b * 2 + 1] ?? 0);
  }
  g.stroke();
}

function draw(c: HTMLCanvasElement, p: Props, view: View, hover: number) {
  const g = c.getContext("2d");
  if (!g) return;
  const col = colors(c);
  const dpr = window.devicePixelRatio || 1;
  g.setTransform(1, 0, 0, 1, 0, 0);
  g.clearRect(0, 0, c.width, c.height);
  g.setTransform(
    view.k * dpr,
    0,
    0,
    view.k * dpr,
    view.tx * dpr,
    view.ty * dpr,
  );
  g.lineWidth = 1 / view.k;
  g.strokeStyle = col.line;
  g.globalAlpha = 0.25;
  g.setLineDash([4 / view.k, 4 / view.k]);
  drawLines(g, p.dashed, p.xy, p.points);
  g.setLineDash([]);
  g.globalAlpha = 0.6;
  drawLines(g, p.links, p.xy, p.points);
  const dim = p.lit.size > 0;
  p.points.forEach((pt, i) => {
    if (!pt.shown) return;
    g.globalAlpha = dim && !p.lit.has(pt.id) ? 0.2 : 1;
    g.fillStyle = col.groups[pt.group] ?? col.line;
    g.beginPath();
    g.arc(p.xy[i * 2] ?? 0, p.xy[i * 2 + 1] ?? 0, pt.r, 0, Math.PI * 2);
    g.fill();
    if (p.lit.has(pt.id)) {
      g.strokeStyle = col.acc;
      g.lineWidth = 2 / view.k;
      g.stroke();
    }
  });
  g.globalAlpha = 1;
  g.fillStyle = col.ink;
  g.font = col.font;
  const scale = 1 / view.k;
  p.points.forEach((pt, i) => {
    const named = i === hover || p.lit.has(pt.id) || view.k > 1.6;
    if (!pt.shown || !named) return;
    g.save();
    g.translate(
      (p.xy[i * 2] ?? 0) + pt.r + 2 * scale,
      (p.xy[i * 2 + 1] ?? 0) + 4 * scale,
    );
    g.scale(scale, scale);
    g.fillText(pt.title, 0, 0);
    g.restore();
  });
}

/** The view that shows every point of `xy` in a `w`×`h` canvas (not closer than 2.5×). */
export function fitView(xy: Float32Array, w: number, h: number): View {
  let [x0, y0, x1, y1] = [Infinity, Infinity, -Infinity, -Infinity];
  for (let i = 0; i + 1 < xy.length; i += 2) {
    const x = xy[i] ?? 0;
    const y = xy[i + 1] ?? 0;
    x0 = Math.min(x0, x);
    x1 = Math.max(x1, x);
    y0 = Math.min(y0, y);
    y1 = Math.max(y1, y);
  }
  if (!Number.isFinite(x0)) return { k: 1, tx: w / 2, ty: h / 2 };
  const pad = 48;
  const k = Math.min(
    2.5,
    (w - pad * 2) / Math.max(1, x1 - x0),
    (h - pad * 2) / Math.max(1, y1 - y0),
  );
  return {
    k,
    tx: w / 2 - ((x0 + x1) / 2) * k,
    ty: h / 2 - ((y0 + y1) / 2) * k,
  };
}

/** The point under (`x`, `y`) on screen, or -1. */
export function pointAt(p: Props, view: View, x: number, y: number): number {
  const wx = (x - view.tx) / view.k;
  const wy = (y - view.ty) / view.k;
  let best = -1;
  let bestD = Number.POSITIVE_INFINITY;
  p.points.forEach((pt, i) => {
    if (!pt.shown) return;
    const d = Math.hypot((p.xy[i * 2] ?? 0) - wx, (p.xy[i * 2 + 1] ?? 0) - wy);
    const hit = Math.max(pt.r + 6 / view.k, 14 / view.k);
    if (d <= hit && d < bestD) {
      best = i;
      bestD = d;
    }
  });
  return best;
}

/**
 * The memory map's drawing (FR-mem-35～39): one canvas, dragged to move,
 * wheeled to zoom; a point clicked opens its note, a point under the mouse
 * shows its title.
 */
export function MapCanvas(props: Props) {
  const ref = useRef<HTMLCanvasElement>(null);
  const [view, setView] = useState<View>({ k: 1, tx: 0, ty: 0 });
  const [hover, setHover] = useState(-1);
  const [grabbing, setGrabbing] = useState(false);
  // a new size clears the canvas: the size in state draws it again
  const [, setSize] = useState("");
  const drag = useRef<{ x: number; y: number; moved: boolean } | null>(null);
  const viewRef = useRef(view);
  viewRef.current = view;
  // the view follows the layout until the person moves or zooms it
  const touched = useRef(false);
  const [size, setSizeNow] = useState<[number, number]>([0, 0]);
  useEffect(() => {
    if (touched.current || size[0] === 0) return;
    setView(fitView(props.xy, size[0], size[1]));
  }, [props.xy, size]);
  useEffect(() => {
    const c = ref.current;
    if (!c) return;
    const resize = () => {
      const dpr = window.devicePixelRatio || 1;
      const w = Math.round(c.clientWidth * dpr);
      const h = Math.round(c.clientHeight * dpr);
      // setting the size clears the canvas, even to the same size: only when it changed
      if (c.width !== w || c.height !== h) {
        c.width = w;
        c.height = h;
        setSize(`${w}x${h}`);
      }
      setSizeNow((old) =>
        old[0] === c.clientWidth && old[1] === c.clientHeight
          ? old
          : [c.clientWidth, c.clientHeight],
      );
    };
    resize();
    const ro =
      typeof ResizeObserver === "undefined" ? null : new ResizeObserver(resize);
    ro?.observe(c);
    return () => ro?.disconnect();
  }, []);
  useEffect(() => {
    const c = ref.current;
    if (!c) return;
    const id = requestAnimationFrame(() => draw(c, props, view, hover));
    return () => cancelAnimationFrame(id);
  });
  useEffect(() => {
    const c = ref.current;
    if (!c) return;
    const onWheel = (e: globalThis.WheelEvent) => {
      e.preventDefault();
      touched.current = true;
      const b = c.getBoundingClientRect();
      const x = e.clientX - b.left;
      const y = e.clientY - b.top;
      const cur = viewRef.current;
      const f = e.deltaY < 0 ? 1.15 : 1 / 1.15;
      const k = Math.min(8, Math.max(0.1, cur.k * f));
      setView({
        k,
        tx: x - ((x - cur.tx) * k) / cur.k,
        ty: y - ((y - cur.ty) * k) / cur.k,
      });
    };
    c.addEventListener("wheel", onWheel, { passive: false });
    return () => c.removeEventListener("wheel", onWheel);
  }, []);
  const local = (e: PointerEvent) => {
    const b = e.currentTarget.getBoundingClientRect();
    return { x: e.clientX - b.left, y: e.clientY - b.top };
  };
  const cursor = grabbing ? "grabbing" : hover >= 0 ? "pointer" : "grab";
  return (
    <canvas
      ref={ref}
      className="mem-map-canvas"
      style={{ cursor }}
      role="img"
      aria-label={props.label}
      data-points={props.points.filter((p) => p.shown).length}
      data-lit={props.lit.size}
      onPointerDown={(e) => {
        touched.current = true;
        setGrabbing(true);
        e.currentTarget.setPointerCapture?.(e.pointerId);
        drag.current = { ...local(e), moved: false };
      }}
      onPointerMove={(e) => {
        const at = local(e);
        const d = drag.current;
        if (d) {
          if (Math.abs(at.x - d.x) + Math.abs(at.y - d.y) > 2) d.moved = true;
          setView((cur) => ({
            ...cur,
            tx: cur.tx + at.x - d.x,
            ty: cur.ty + at.y - d.y,
          }));
          drag.current = { ...at, moved: d.moved };
          return;
        }
        setHover(pointAt(props, view, at.x, at.y));
      }}
      onPointerUp={(e) => {
        const d = drag.current;
        drag.current = null;
        setGrabbing(false);
        e.currentTarget.releasePointerCapture?.(e.pointerId);
        if (d?.moved) return;
        const { x, y } = local(e);
        const i = pointAt(props, view, x, y);
        const pt = props.points[i];
        if (pt) props.onOpen(pt.id);
      }}
      onPointerCancel={() => {
        drag.current = null;
        setGrabbing(false);
      }}
      onPointerLeave={() => {
        if (!drag.current) setHover(-1);
      }}
    />
  );
}
