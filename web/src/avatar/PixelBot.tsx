import { useFrame } from "./clock";
import {
  type Cell,
  H,
  type SpriteOptions,
  sprite,
  spriteOf,
  VIEW,
  W,
} from "./pix";

/** Cells across the cropped face. */
const CROP = 18;

export type PixelBotProps = SpriteOptions & {
  /** Pixels per cell. */
  scale?: number;
  title?: string;
  /** Cut away the empty margin, leaving the 18x18 cells around the face. */
  crop?: boolean;
  /** Show the whole 32x32 canvas (wings, long props) instead of the usual 28x26 window. */
  full?: boolean;
  /** Show this window of the canvas (cells), for thumbnails of one part. */
  view?: { x: number; y: number; w: number; h: number };
  /** Draw these cells instead of working them out from the other options. */
  cells?: Cell[];
};

function box(crop?: boolean, full?: boolean) {
  if (crop) return { x: 7, y: 9, w: CROP, h: CROP };
  if (full) return { x: 0, y: 0, w: W, h: H };
  return VIEW;
}

export function PixelBot({
  scale = 4,
  title,
  crop,
  full,
  view,
  cells: given,
  ...opts
}: PixelBotProps) {
  const frame = useFrame(given ? undefined : opts.state);
  const cells =
    given ??
    (opts.face
      ? spriteOf(opts.face, opts.state, frame)
      : sprite({ ...opts, frame }));
  const v = view ?? box(crop, full);
  return (
    <svg
      width={v.w * scale}
      height={v.h * scale}
      viewBox={`${v.x} ${v.y} ${v.w} ${v.h}`}
      shapeRendering="crispEdges"
      data-state={opts.state}
      role={title ? "img" : "presentation"}
      aria-label={title}
    >
      {cells.map((c) => (
        <rect
          key={`${c.x},${c.y}`}
          x={c.x}
          y={c.y}
          width={1}
          height={1}
          fill={c.fill}
          fillOpacity={c.a}
        />
      ))}
    </svg>
  );
}
