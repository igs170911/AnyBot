import { type ReactNode, useEffect, useRef, useState } from "react";
import { composing as imeKey } from "../../lib/ime";
import { Held } from "../../lib/liveHeld";
import {
  keyInput,
  type LiveInput,
  modsOf,
  wheelPixels,
  wheelTurn,
} from "../../lib/liveInput";
import { ownsAllKeys } from "../../lib/useFullscreen";
import { Button } from "../../ui/Button";
import { TextArea } from "../../ui/TextArea";
import { useDrive } from "./useDrive";

type Turn = Extract<LiveInput, { type: "wheel" }>;

/** The buttons of a mouse as a browser numbers them, each with its bit in `buttons`. */
const BUTTONS = [
  { name: "left", bit: 1 },
  { name: "middle", bit: 4 },
  { name: "right", bit: 2 },
] as const;

/**
 * The picture. What the person does on it (a press, the wheel, a key, an input method, a paste) goes to what it
 * shows, and the first of it takes the picture over (the Bot waits); a pointer only passing over is not that.
 */
export function Shot({
  size,
  children,
  taken,
  driveLabel,
  take,
  send,
  whole,
}: {
  /** The size of the picture in `children` (a press is told in it). */
  size: { w: number; h: number };
  /** The picture: an `<img>` or a `<video>` with the class `live-shot`. */
  children: ReactNode;
  taken: boolean;
  driveLabel: string;
  /** Take the picture over (the Bot pauses). */
  take: () => Promise<unknown>;
  send: (input: LiveInput) => void;
  /** The picture is a whole screen: it has a middle button, keys that stay down and a wheel with notches. */
  whole?: boolean;
}) {
  const surface = useRef<HTMLButtonElement>(null);
  const keys = useRef<HTMLTextAreaElement>(null);
  const buttons = useRef(0);
  const drags = useRef(new Set<AbortController>());
  const composing = useRef(false);
  /** Only the system's own key was pressed since it went down: letting it go opens the start menu there too. */
  const metaAlone = useRef(false);
  const drive = useDrive(taken, take, send);
  const driving = useRef(drive);
  driving.current = drive;
  const [held] = useState(() => new Held((input) => driving.current(input)));
  const go = (input: LiveInput) => {
    drive(input);
    if (whole && input.type !== "move" && input.type !== "wheel")
      held.sent(input, buttons.current);
  };
  useEffect(() => {
    const open = drags.current;
    return () => {
      for (const drag of open) drag.abort();
      open.clear();
    };
  }, []);
  useEffect(() => {
    if (!whole) return;
    const up = (e: KeyboardEvent) => held.up(e, modsOf(e));
    const away = () => held.drop();
    window.addEventListener("keyup", up, true);
    window.addEventListener("blur", away);
    return () => {
      window.removeEventListener("keyup", up, true);
      window.removeEventListener("blur", away);
      away();
    };
  }, [whole, held]);
  /** Where in the picture a mouse event happened (it is shown scaled). */
  const at = (e: { clientX: number; clientY: number }) => {
    const r = surface.current
      ?.querySelector(".live-shot")
      ?.getBoundingClientRect();
    const { w, h } = size;
    if (!r || r.width === 0) return { x: 0, y: 0, w, h };
    return {
      x: ((e.clientX - r.left) * w) / r.width,
      y: ((e.clientY - r.top) * h) / r.height,
      w,
      h,
    };
  };
  // the browser tells it once a frame, and the server does only the newest of what piled up
  const move = (e: MouseEvent | React.MouseEvent) =>
    go({ type: "move", buttons: buttons.current, ...at(e) });
  // the wheel is the picture's, not the drawer's: a listener that may stop the page from scrolling. A touchpad
  // tells it many times a frame: it is added up and told once a frame, so the page never runs behind the hand
  useEffect(() => {
    const el = surface.current;
    if (!taken || !el) return;
    let turn: Turn | null = null;
    let frame = 0;
    const flush = () => {
      cancelAnimationFrame(frame);
      frame = 0;
      if (turn) go(turn);
      turn = null;
    };
    const wheel = (e: WheelEvent) => {
      e.preventDefault();
      const now = whole
        ? { ...wheelTurn(e, size.h), mods: modsOf(e) }
        : wheelPixels(e, size.h);
      const next: Turn = { type: "wheel", ...at(e), ...now };
      // notches and pixels, or with and without Ctrl, are not one turn
      const same =
        turn?.fine === next.fine && `${turn?.mods}` === `${next.mods}`;
      if (turn && !same) flush();
      turn = {
        ...next,
        dx: (turn?.dx ?? 0) + next.dx,
        dy: (turn?.dy ?? 0) + next.dy,
      };
      if (!frame) frame = requestAnimationFrame(flush);
    };
    el.addEventListener("wheel", wheel, { passive: false });
    return () => {
      el.removeEventListener("wheel", wheel);
      flush();
    };
  });
  const press = (e: React.MouseEvent) => {
    const pressed = BUTTONS[e.button];
    if (!pressed || (pressed.name === "middle" && !whole)) return;
    e.preventDefault();
    metaAlone.current = false;
    keys.current?.focus({ preventScroll: true });
    const { name: button, bit } = pressed;
    buttons.current |= bit;
    const mods = modsOf(e);
    go({
      type: "down",
      button,
      count: Math.max(1, e.detail),
      mods,
      ...at(e),
    });
    // the drag goes on outside the picture, and the release is told wherever it is
    const over = new AbortController();
    const { signal } = over;
    drags.current.add(over);
    const release = (u: MouseEvent) => {
      if (u.button !== e.button) return;
      over.abort();
      drags.current.delete(over);
      buttons.current &= ~bit;
      go({ type: "up", button, count: 1, mods: modsOf(u), ...at(u) });
    };
    window.addEventListener("mousemove", move, { signal });
    window.addEventListener("mouseup", release, { signal });
  };
  /** Text came in (an input method, a paste, a keyboard with no key names): it is sent, and the box is empty again. */
  const typed = (text: string) => {
    if (keys.current) keys.current.value = "";
    if (text) go({ type: "text", text });
  };
  return (
    <div className="live-drive-box">
      <Button
        ref={surface}
        variant="ghost"
        className="live-drive"
        aria-label={driveLabel}
        onMouseDown={press}
        onMouseMove={(e) => {
          if (buttons.current === 0) move(e);
        }}
        onContextMenu={(e) => e.preventDefault()}
      >
        {children}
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
            isComposing: composing.current || imeKey(e),
            altGraph: e.getModifierState("AltGraph"),
          });
          metaAlone.current = e.key === "Meta";
          if (!input) return;
          e.preventDefault();
          // the key is the picture's: Esc there does not close the drawer here
          e.stopPropagation();
          go(
            whole && e.code && input.type === "key"
              ? { ...input, code: e.code }
              : input,
          );
        }}
        onKeyUp={(e) => {
          if (!whole || e.key !== "Meta" || !metaAlone.current) return;
          if (ownsAllKeys()) go({ type: "key", key: "Meta", mods: [] });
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
          // Firefox tells the end of a composition again as an input: its words are sent and the box is empty by then
          if (!composing.current) typed(e.currentTarget.value);
        }}
      />
    </div>
  );
}
