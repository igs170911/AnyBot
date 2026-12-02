import { H, type SpriteOptions, sprite, W } from "./pix";

/** Cells across the cropped face. */
const CROP = 18;

export type PixelBotProps = SpriteOptions & {
  /** Pixels per cell. */
  scale?: number;
  title?: string;
  /** Cut away the empty margin, leaving the 18x18 cells around the face. */
  crop?: boolean;
};

export function PixelBot({ scale = 4, title, crop, ...opts }: PixelBotProps) {
  const cells = sprite(opts);
  return (
    <svg
      width={(crop ? CROP : W) * scale}
      height={(crop ? CROP : H) * scale}
      viewBox={crop ? `4 6 ${CROP} ${CROP}` : `0 0 ${W} ${H}`}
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
        />
      ))}
    </svg>
  );
}
