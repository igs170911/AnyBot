import { useRef } from "react";
import { Button } from "../../ui/Button";

/** One picture of a live view: base64 data, its size, and its type (a browser tab sends JPEG, a screen PNG). */
export type ShotFrame = { data: string; w: number; h: number; mime?: string };

/** What the person did, in the picture's own pixels (`w`, `h` is the picture's size). */
export type ShotInput =
  | { type: "click"; x: number; y: number; w: number; h: number }
  | {
      type: "wheel";
      x: number;
      y: number;
      w: number;
      h: number;
      dx: number;
      dy: number;
    }
  | { type: "key"; key: string };

/** The picture; while the person drives, clicks, the wheel and keys go to what it shows. */
export function Shot({
  frame,
  taken,
  alt,
  driveLabel,
  send,
}: {
  frame: ShotFrame;
  taken: boolean;
  alt: string;
  driveLabel: string;
  send: (input: ShotInput) => Promise<unknown>;
}) {
  const img = useRef<HTMLImageElement>(null);
  /** Where in the picture a mouse event happened (it is shown scaled). */
  const at = (e: { clientX: number; clientY: number }) => {
    const r = img.current?.getBoundingClientRect();
    const size = { w: frame.w, h: frame.h };
    if (!r || r.width === 0) return { x: 0, y: 0, ...size };
    return {
      x: ((e.clientX - r.left) * frame.w) / r.width,
      y: ((e.clientY - r.top) * frame.h) / r.height,
      ...size,
    };
  };
  const go = (input: ShotInput) => void send(input).catch(() => undefined);
  const picture = (
    <img
      ref={img}
      className="live-shot"
      alt={alt}
      src={`data:${frame.mime ?? "image/jpeg"};base64,${frame.data}`}
      width={frame.w || undefined}
      height={frame.h || undefined}
    />
  );
  if (!taken) return picture;
  return (
    <Button
      variant="ghost"
      className="live-drive"
      aria-label={driveLabel}
      onClick={(e) => go({ type: "click", ...at(e) })}
      onWheel={(e) =>
        go({ type: "wheel", ...at(e), dx: e.deltaX, dy: e.deltaY })
      }
      onKeyDown={(e) => {
        if (e.metaKey || e.ctrlKey || e.altKey) return;
        e.preventDefault();
        go({ type: "key", key: e.key });
      }}
    >
      {picture}
    </Button>
  );
}
