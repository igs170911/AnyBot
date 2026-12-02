import type { FaceData } from "./face";
import { PixelBot } from "./PixelBot";
import { SHAPES, type Shape } from "./pix";
import type { State } from "./states";

export type { FaceData } from "./face";

function asShape(s: string): Shape {
  return SHAPES.find((x) => x === s) ?? "squircle";
}

/** A Bot's face as stored by the server, drawn as a pixel avatar. */
export function BotFace({
  face,
  scale = 4,
  title,
  state,
  crop,
  full,
  view,
}: {
  face: FaceData;
  scale?: number;
  title?: string;
  state?: State;
  crop?: boolean;
  full?: boolean;
  view?: { x: number; y: number; w: number; h: number };
}) {
  return (
    <PixelBot
      shape={asShape(face.shape)}
      color={face.color}
      face={{ ...face, shape: asShape(face.shape) }}
      state={state}
      scale={scale}
      crop={crop}
      full={full}
      view={view}
      title={title}
    />
  );
}
