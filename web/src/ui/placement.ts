/** Where a popover goes: pure geometry, no DOM (the hook in usePlacement.ts applies it). */

/** Least distance kept between a popover and the window's edge. */
export const EDGE = 12;
/** Distance between a popover and the thing that opened it. */
export const GAP = 8;

export type Box = { left: number; top: number; width: number; height: number };
export type Size = { width: number; height: number };

export type Side = "auto" | "below" | "above" | "left" | "right";
export type Align = "start" | "end";

export type PlacementOptions = {
  /** `auto` hangs below and flips above when there is more room there. */
  side?: Side;
  /** Which edge of the opener the popover lines up with (below or above). */
  align?: Align;
  gap?: number;
  edge?: number;
};

export type Placed = {
  left: number;
  top: number;
  maxHeight: number;
  maxWidth: number;
  side: "below" | "above" | "left" | "right";
};

const clamp = (v: number, lo: number, hi: number) =>
  Math.max(lo, Math.min(v, Math.max(lo, hi)));

/**
 * The position of a popover of `pop` size next to `anchor` inside `view`.
 * It keeps `edge` pixels from every window edge, flips to the roomier side,
 * slides sideways when it would stick out, and caps its height so the
 * caller can scroll inside it.
 */
export function computePlacement(
  anchor: Box,
  pop: Size,
  view: Size,
  opts: PlacementOptions = {},
): Placed {
  const edge = opts.edge ?? EDGE;
  const gap = opts.gap ?? GAP;
  const align = opts.align ?? "start";
  const want = opts.side ?? "auto";
  const maxWidth = Math.max(view.width - 2 * edge, 0);
  const width = Math.min(pop.width, maxWidth);
  const roomBelow = view.height - edge - (anchor.top + anchor.height + gap);
  const roomAbove = anchor.top - gap - edge;

  if (want === "left" || want === "right") {
    const roomLeft = anchor.left - gap - edge;
    const roomRight = view.width - edge - (anchor.left + anchor.width + gap);
    const toLeft =
      want === "left"
        ? roomLeft >= width || roomLeft >= roomRight
        : roomRight < width && roomLeft > roomRight;
    const maxHeight = Math.max(view.height - 2 * edge, 0);
    const height = Math.min(pop.height, maxHeight);
    const centre = anchor.top + anchor.height / 2 - height / 2;
    return {
      left: toLeft
        ? clamp(anchor.left - gap - width, edge, view.width - edge - width)
        : clamp(
            anchor.left + anchor.width + gap,
            edge,
            view.width - edge - width,
          ),
      top: clamp(centre, edge, view.height - edge - height),
      maxHeight,
      maxWidth,
      side: toLeft ? "left" : "right",
    };
  }

  const flips = pop.height > roomBelow && roomAbove > roomBelow;
  const below = want === "above" ? false : !flips;
  const room = Math.max(below ? roomBelow : roomAbove, 0);
  const height = Math.min(pop.height, room);
  const wantLeft =
    align === "end" ? anchor.left + anchor.width - width : anchor.left;
  return {
    left: clamp(wantLeft, edge, view.width - edge - width),
    top: below ? anchor.top + anchor.height + gap : anchor.top - gap - height,
    maxHeight: room,
    maxWidth,
    side: below ? "below" : "above",
  };
}
