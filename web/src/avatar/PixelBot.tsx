import { H, type SpriteOptions, sprite, W } from "./pix";

export type PixelBotProps = SpriteOptions & {
  /** Pixels per cell. */
  scale?: number;
  title?: string;
};

export function PixelBot({ scale = 4, title, ...opts }: PixelBotProps) {
  const cells = sprite(opts);
  return (
    <svg
      width={W * scale}
      height={H * scale}
      viewBox={`0 0 ${W} ${H}`}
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
