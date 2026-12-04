import { useEffect, useRef } from "react";
import { keyInput, type LiveInput, modsOf } from "../../lib/liveInput";
import type { LiveFrame } from "../../lib/liveSocket";
import { Button } from "../../ui/Button";
import { TextArea } from "../../ui/TextArea";
import { reasonOf, toast } from "../../ui/toastStore";

/** The most often a moving pointer is told (a drag is told as often; the press and the release are never dropped). */
const MOVE_EVERY_MS = 30;

/**
 * The picture. What the person does on it (a press, the wheel, a key, an input method, a paste) goes to what it
 * shows, and the first of it takes the picture over (the Bot waits); a pointer only passing over is not that.
 */
export function Shot({
  frame,
  taken,
  alt,
  driveLabel,
  take,
  send,
}: {
  frame: LiveFrame;
  taken: boolean;
  alt: string;
  driveLabel: string;
  /** Take the picture over (the Bot pauses). */
  take: () => Promise<unknown>;
  send: (input: LiveInput) => void;
}) {
  const img = useRef<HTMLImageElement>(null);
  const surface = useRef<HTMLButtonElement>(null);
  const keys = useRef<HTMLTextAreaElement>(null);
  const last = useRef({ at: 0, held: 0 });
  const composing = useRef(false);
  /** The take-over the first input made, so the ones after it wait for it and none makes another. */
  const taking = useRef<Promise<unknown> | null>(null);
  useEffect(() => {
    if (!taken) taking.current = null;
  }, [taken]);
  const go = (input: LiveInput) => {
    if (taken) return send(input);
    // hovering is not driving
    if (input.type === "move") return;
    if (!taking.current) {
      taking.current = take().catch((err) => {
        taking.current = null;
        toast.failed(reasonOf(err));
        throw err;
      });
    }
    taking.current.then(() => send(input)).catch(() => undefined);
  };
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
  const move = (e: MouseEvent | React.MouseEvent) => {
    const now = Date.now();
    if (now - last.current.at < MOVE_EVERY_MS) return;
    last.current.at = now;
    go({ type: "move", buttons: last.current.held, ...at(e) });
  };
  // the wheel is the picture's, not the drawer's: a listener that may stop the page from scrolling
  useEffect(() => {
    const el = surface.current;
    if (!taken || !el) return;
    const wheel = (e: WheelEvent) => {
      e.preventDefault();
      go({ type: "wheel", ...at(e), dx: e.deltaX, dy: e.deltaY });
    };
    el.addEventListener("wheel", wheel, { passive: false });
    return () => el.removeEventListener("wheel", wheel);
  });
  const press = (e: React.MouseEvent) => {
    if (e.button > 2 || e.button === 1) return;
    e.preventDefault();
    keys.current?.focus();
    const button = e.button === 2 ? "right" : "left";
    last.current.held = e.button === 2 ? 2 : 1;
    last.current.at = 0;
    const mods = modsOf(e);
    go({
      type: "down",
      button,
      count: Math.max(1, e.detail),
      mods,
      ...at(e),
    });
    // the drag goes on outside the picture, and the release is told wherever it is
    const drag = (m: MouseEvent) => move(m);
    const release = (u: MouseEvent) => {
      window.removeEventListener("mousemove", drag);
      window.removeEventListener("mouseup", release);
      last.current.held = 0;
      go({ type: "up", button, count: 1, mods: modsOf(u), ...at(u) });
    };
    window.addEventListener("mousemove", drag);
    window.addEventListener("mouseup", release);
  };
  /** Text came in (an input method, a paste, a keyboard with no key names): it is sent, and the box is empty again. */
  const typed = (text: string) => {
    if (keys.current) keys.current.value = "";
    if (text) go({ type: "text", text });
  };
  const picture = (
    <img
      ref={img}
      className="live-shot"
      alt={alt}
      src={frame.url}
      width={frame.w || undefined}
      height={frame.h || undefined}
      draggable={false}
    />
  );
  return (
    <div className="live-drive-box">
      <Button
        ref={surface}
        variant="ghost"
        className="live-drive"
        aria-label={driveLabel}
        onMouseDown={press}
        onMouseMove={(e) => {
          if (last.current.held === 0) move(e);
        }}
        onContextMenu={(e) => e.preventDefault()}
      >
        {picture}
      </Button>
      <TextArea
        ref={keys}
        className="live-keys"
        aria-label={driveLabel}
        tabIndex={-1}
        onKeyDown={(e) => {
          const input = keyInput({
            key: e.key,
            ctrlKey: e.ctrlKey,
            altKey: e.altKey,
            shiftKey: e.shiftKey,
            metaKey: e.metaKey,
            isComposing: composing.current || e.nativeEvent.isComposing,
          });
          if (!input) return;
          e.preventDefault();
          go(input);
        }}
        onCompositionStart={() => {
          composing.current = true;
        }}
        onCompositionEnd={(e) => {
          composing.current = false;
          typed(e.data);
        }}
        onPaste={(e) => {
          e.preventDefault();
          typed(e.clipboardData.getData("text"));
        }}
        onInput={(e) => {
          const data = (e.nativeEvent as InputEvent).data;
          if (!composing.current && data) typed(data);
        }}
      />
    </div>
  );
}
