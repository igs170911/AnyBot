import {
  type PointerEvent,
  type RefObject,
  useCallback,
  useEffect,
  useRef,
  useState,
} from "react";
import { wheelPixels } from "../../../lib/liveInput";
import { between, clampK, type Size, type View, zoomAt } from "./view";

/** How long the map takes to glide to a new view. */
const GLIDE_MS = 260;
/** Fingers and mice shake: less than this is a click, not a drag. */
const STILL = 4;

type Pt = { x: number; y: number };

function calm(): boolean {
  return (
    typeof matchMedia === "function" &&
    matchMedia("(prefers-reduced-motion: reduce)").matches
  );
}

/** Keeps the drawing surface as sharp as the screen, and tells its size. */
function useSize(ref: RefObject<HTMLCanvasElement | null>): Size {
  const [size, setSize] = useState<Size>({ w: 0, h: 0 });
  useEffect(() => {
    const c = ref.current;
    if (!c) return;
    const resize = () => {
      const dpr = window.devicePixelRatio || 1;
      const [w, h] = [c.clientWidth, c.clientHeight];
      // setting the size clears the canvas, even to the same size: only when it changed
      if (c.width !== Math.round(w * dpr)) c.width = Math.round(w * dpr);
      if (c.height !== Math.round(h * dpr)) c.height = Math.round(h * dpr);
      setSize((old) => (old.w === w && old.h === h ? old : { w, h }));
    };
    resize();
    const ro =
      typeof ResizeObserver === "undefined" ? null : new ResizeObserver(resize);
    ro?.observe(c);
    return () => ro?.disconnect();
  }, [ref]);
  return size;
}

/**
 * Moving around the map: a drag or one finger moves it, the wheel zooms by how
 * far it turned, two fingers pinch, and `glide` slides to a view. `tap` gets
 * a press that did not move. `now` is the view this instant, before the next
 * render.
 */
export function useMapView(
  ref: RefObject<HTMLCanvasElement | null>,
  tap: (at: Pt) => void,
) {
  const size = useSize(ref);
  const [view, setNow] = useState<View>({ k: 1, tx: 0, ty: 0 });
  const [grabbing, setGrabbing] = useState(false);
  const now = useRef(view);
  const gliding = useRef(0);
  const down = useRef(new Map<number, Pt>());
  const moved = useRef(false);
  const set = useCallback((v: View) => {
    cancelAnimationFrame(gliding.current);
    now.current = v;
    setNow(v);
  }, []);
  const glide = useCallback(
    (to: View) => {
      if (calm()) return set(to);
      cancelAnimationFrame(gliding.current);
      const from = now.current;
      const t0 = performance.now();
      const step = () => {
        const t = Math.min(1, (performance.now() - t0) / GLIDE_MS);
        now.current = between(from, to, t);
        setNow(now.current);
        if (t < 1) gliding.current = requestAnimationFrame(step);
      };
      step();
    },
    [set],
  );
  useEffect(() => () => cancelAnimationFrame(gliding.current), []);
  useEffect(() => {
    const c = ref.current;
    if (!c) return;
    const onWheel = (e: WheelEvent) => {
      e.preventDefault();
      const b = c.getBoundingClientRect();
      // a trackpad pinch comes as a wheel with ctrl, in much smaller steps
      const speed = e.ctrlKey ? 0.01 : 0.002;
      const turn = Math.max(-300, Math.min(300, wheelPixels(e, 600).dy));
      const cur = now.current;
      const k = clampK(cur.k * Math.exp(-turn * speed));
      set(zoomAt(cur, k, e.clientX - b.left, e.clientY - b.top));
    };
    c.addEventListener("wheel", onWheel, { passive: false });
    return () => c.removeEventListener("wheel", onWheel);
  }, [ref, set]);
  const local = (e: PointerEvent): Pt => {
    const b = e.currentTarget.getBoundingClientRect();
    return { x: e.clientX - b.left, y: e.clientY - b.top };
  };
  const drag = (e: PointerEvent, was: Pt, at: Pt) => {
    const cur = now.current;
    const other = [...down.current].find(([id]) => id !== e.pointerId)?.[1];
    if (!other) {
      if (!moved.current && Math.hypot(at.x - was.x, at.y - was.y) < STILL)
        return;
      moved.current = true;
      set({ ...cur, tx: cur.tx + at.x - was.x, ty: cur.ty + at.y - was.y });
    } else {
      const far = (p: Pt) => Math.hypot(p.x - other.x, p.y - other.y) || 1;
      const mid = (p: Pt) => ({
        x: (p.x + other.x) / 2,
        y: (p.y + other.y) / 2,
      });
      const [a, b] = [mid(was), mid(at)];
      const z = zoomAt(cur, (cur.k * far(at)) / far(was), a.x, a.y);
      set({ ...z, tx: z.tx + b.x - a.x, ty: z.ty + b.y - a.y });
    }
    down.current.set(e.pointerId, at);
  };
  const lift = (e: PointerEvent, press: boolean) => {
    if (!down.current.delete(e.pointerId)) return;
    e.currentTarget.releasePointerCapture?.(e.pointerId);
    if (down.current.size > 0) return;
    setGrabbing(false);
    if (press && !moved.current) tap(local(e));
  };
  const pointer = {
    onPointerDown: (e: PointerEvent) => {
      cancelAnimationFrame(gliding.current);
      // the second finger makes it a pinch: lifting it is not a press
      moved.current = down.current.size > 0;
      down.current.set(e.pointerId, local(e));
      e.currentTarget.setPointerCapture?.(e.pointerId);
      setGrabbing(true);
    },
    onPointerMove: (e: PointerEvent) => {
      const was = down.current.get(e.pointerId);
      if (was) drag(e, was, local(e));
    },
    onPointerUp: (e: PointerEvent) => lift(e, true),
    onPointerCancel: (e: PointerEvent) => lift(e, false),
  };
  return { size, view, now, set, glide, grabbing, pointer, local };
}
