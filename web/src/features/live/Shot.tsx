import { useRef } from "react";
import type { LiveInput } from "../../lib/liveInput";
import type { LiveFrame } from "../../lib/liveSocket";
import { Button } from "../../ui/Button";

/** The picture; while the person drives, clicks, the wheel and keys go to what it shows. */
export function Shot({
  frame,
  taken,
  alt,
  driveLabel,
  send,
}: {
  frame: LiveFrame;
  taken: boolean;
  alt: string;
  driveLabel: string;
  send: (input: LiveInput) => void;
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
  const picture = (
    <img
      ref={img}
      className="live-shot"
      alt={alt}
      src={frame.url}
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
      onClick={(e) => send({ type: "click", ...at(e) })}
      onWheel={(e) =>
        send({ type: "wheel", ...at(e), dx: e.deltaX, dy: e.deltaY })
      }
      onKeyDown={(e) => {
        if (e.metaKey || e.ctrlKey || e.altKey) return;
        e.preventDefault();
        send({ type: "key", key: e.key });
      }}
    >
      {picture}
    </Button>
  );
}
