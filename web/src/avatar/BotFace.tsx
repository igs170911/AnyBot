import { PixelBot } from "./PixelBot";
import { ACCESSORIES, type Accessory, SHAPES, type Shape } from "./pix";
import type { State } from "./states";

export type FaceData = {
  shape: string;
  accessory: string | null;
  color: string;
};

function asShape(s: string): Shape {
  return SHAPES.find((x) => x === s) ?? "squircle";
}

function asAccessory(a: string | null): Accessory | null {
  return ACCESSORIES.find((x) => x === a) ?? null;
}

/** A Bot's face as stored by the server, drawn as a pixel avatar. */
export function BotFace({
  face,
  scale = 4,
  title,
  state,
  crop,
}: {
  face: FaceData;
  scale?: number;
  title?: string;
  state?: State;
  crop?: boolean;
}) {
  return (
    <PixelBot
      shape={asShape(face.shape)}
      accessory={asAccessory(face.accessory)}
      color={face.color}
      state={state}
      scale={scale}
      crop={crop}
      title={title}
    />
  );
}
