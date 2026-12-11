import { type KeyboardEvent, type PointerEvent, useRef } from "react";
import { useT } from "../i18n";
import {
  rangeOf,
  resetWidth,
  type Side,
  STEP,
  setWidth,
  useResizable,
  useSideWidth,
} from "./sideWidth";
import "./splitter.css";

/**
 * The line at the edge of a side panel that drags it wider or narrower: a thin line with a wider
 * grip, a col-resize cursor, the arrow keys move it 16px, Home/End go to the ends and a double
 * click puts the default back. `edge` is the panel's side the line is on: "end" for a panel at the
 * left (dragging right makes it wider), "start" for one at the right.
 */
export function Splitter({
  value,
  min,
  max,
  edge,
  label,
  onChange,
  onReset,
}: {
  value: number;
  min: number;
  max: number;
  edge: "start" | "end";
  label: string;
  onChange: (width: number) => void;
  onReset: () => void;
}) {
  const drag = useRef<{ x: number; w: number } | null>(null);
  // dragging toward the panel's outside makes it wider
  const grow = edge === "end" ? 1 : -1;
  const to = (w: number) => onChange(Math.min(max, Math.max(min, w)));
  const down = (e: PointerEvent<HTMLHRElement>) => {
    if (e.button !== 0) return;
    e.preventDefault();
    e.currentTarget.setPointerCapture?.(e.pointerId);
    drag.current = { x: e.clientX, w: value };
    document.documentElement.dataset.resizing = "true";
  };
  const move = (e: PointerEvent<HTMLHRElement>) => {
    const d = drag.current;
    if (d) to(d.w + grow * (e.clientX - d.x));
  };
  const up = (e: PointerEvent<HTMLHRElement>) => {
    if (!drag.current) return;
    drag.current = null;
    e.currentTarget.releasePointerCapture?.(e.pointerId);
    delete document.documentElement.dataset.resizing;
  };
  const key = (e: KeyboardEvent<HTMLHRElement>) => {
    const next: Record<string, number> = {
      ArrowLeft: value - grow * STEP,
      ArrowRight: value + grow * STEP,
      Home: min,
      End: max,
    };
    const w = next[e.key];
    if (w === undefined) return;
    e.preventDefault();
    to(w);
  };
  return (
    <hr
      className="ui-splitter"
      data-edge={edge}
      aria-orientation="vertical"
      aria-label={label}
      aria-valuenow={Math.round(value)}
      aria-valuemin={min}
      aria-valuemax={max}
      title={label}
      tabIndex={0}
      onPointerDown={down}
      onPointerMove={move}
      onPointerUp={up}
      onPointerCancel={up}
      onLostPointerCapture={up}
      onKeyDown={key}
      onDoubleClick={onReset}
    />
  );
}

type SplitterProps = Parameters<typeof Splitter>[0];

/**
 * The splitter of one of the app's side panels, kept per device: the Bot list ("rail", its line at
 * its right) or a drawer ("drawer", "wide", the line at its left). Null where nothing resizes (a
 * phone, a touch screen): `{split ? <Splitter {...split} /> : null}`.
 */
export function useSideSplit(side: Side): SplitterProps | null {
  const t = useT();
  const on = useResizable();
  const width = useSideWidth(side);
  if (!on) return null;
  const { min, max } = rangeOf(side);
  return {
    value: width,
    min,
    max,
    edge: side === "rail" ? "end" : "start",
    label: t(side === "rail" ? "ui.splitter.rail" : "ui.splitter.drawer"),
    onChange: (w) => setWidth(side, w),
    onReset: () => resetWidth(side),
  };
}
