import {
  type CSSProperties,
  type ReactNode,
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import { Held } from "../../lib/liveHeld";
import {
  type LiveInput,
  type LivePoint,
  modsOf,
  wheelPixels,
  wheelTurn,
} from "../../lib/liveInput";
import { type Mod, toggled, withMods } from "../../lib/stickyMods";
import { Button } from "../../ui/Button";
import { TOUCH, useMedia } from "../../ui/useMedia";
import { KeyBoard } from "./KeyBoard";
import { type KeysHandle, LiveKeys } from "./LiveKeys";
import { LivePad } from "./LivePad";
import { useDrive } from "./useDrive";
import { useKeyboardAway } from "./useKeyboardAway";
import { useHand, useTouch } from "./useTouch";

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
  mac,
  there,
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
  /** That screen is a Mac's. */
  mac?: boolean;
  /** What is typed goes through the input method of that computer, not of this one. */
  there?: boolean;
}) {
  const surface = useRef<HTMLButtonElement>(null);
  const keys = useRef<KeysHandle>(null);
  const buttons = useRef(0);
  const drags = useRef(new Set<AbortController>());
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
  const wheelCtx = useRef({ whole, size, at, go });
  wheelCtx.current = { whole, size, at, go };
  useEffect(() => {
    const el = surface.current;
    if (!taken || !el) return;
    let turn: Turn | null = null;
    let frame = 0;
    const flush = () => {
      cancelAnimationFrame(frame);
      frame = 0;
      if (turn) wheelCtx.current.go(turn);
      turn = null;
    };
    const wheel = (e: WheelEvent) => {
      e.preventDefault();
      const ctx = wheelCtx.current;
      const now = ctx.whole
        ? { ...wheelTurn(e, ctx.size.h), mods: modsOf(e) }
        : wheelPixels(e, ctx.size.h);
      const next: Turn = { type: "wheel", ...ctx.at(e), ...now };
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
  }, [taken]);
  const press = (e: React.MouseEvent) => {
    const pressed = BUTTONS[e.button];
    if (!pressed || (pressed.name === "middle" && !whole)) return;
    e.preventDefault();
    // words still being made go in where they were typed, before the press moves the cursor there
    keys.current?.press(e, e.currentTarget.getBoundingClientRect());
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
  const touch = useMedia(TOUCH);
  const hand = useHand();
  const [typing, setTyping] = useState(false);
  const [mods, setMods] = useState<Mod[]>([]);
  const closed = useCallback(() => {
    setTyping(false);
    setMods([]);
  }, []);
  useKeyboardAway(typing, () => keys.current?.close());
  /** A key of the phone or of the row above it: with what is held for it, once. */
  const type = (input: LiveInput) => {
    const held = withMods(mods, input);
    if (held) setMods([]);
    go(held ?? input);
  };
  /** The keyboard is the picture's, and the words being made are seen at `spot`. */
  const typeAt = (spot: LivePoint | null) => {
    const r = surface.current?.getBoundingClientRect();
    if (!spot || !r) return keys.current?.open();
    const clientX = r.left + (spot.x / spot.w) * r.width;
    const clientY = r.top + (spot.y / spot.h) * r.height;
    keys.current?.press({ clientX, clientY }, r);
  };
  useTouch(
    surface,
    touch,
    hand,
    at,
    (input, down) => {
      // words still being made go in where they were typed, before the press moves the cursor there
      if (typing && input.type === "down") typeAt(input);
      if (down !== undefined) buttons.current = down;
      go(input);
    },
    whole === true,
  );
  // enlarged by the button, the place touched last comes to the middle; by two fingers, the middle stays
  const frame = useRef<HTMLDivElement>(null);
  const zoomed = useRef(hand.zoom);
  useLayoutEffect(() => {
    const el = frame.current;
    const by = hand.zoom / zoomed.current;
    zoomed.current = hand.zoom;
    if (!el || by === 1) return;
    const { clientWidth: w, clientHeight: h } = el;
    if (by === hand.zoom) {
      const spot = hand.spot.current;
      el.scrollLeft = spot ? (spot.x / spot.w) * el.scrollWidth - w / 2 : 0;
      el.scrollTop = spot ? (spot.y / spot.h) * el.scrollHeight - h / 2 : 0;
      return;
    }
    el.scrollLeft = (el.scrollLeft + w / 2) * by - w / 2;
    el.scrollTop = (el.scrollTop + h / 2) * by - h / 2;
  }, [hand.zoom, hand.spot]);
  const picture = (
    <div className="live-drive-box">
      <Button
        ref={surface}
        variant="ghost"
        className="live-drive"
        data-drag={hand.act === "drag" || undefined}
        aria-label={driveLabel}
        onMouseDown={press}
        onMouseMove={(e) => {
          if (buttons.current === 0) move(e);
        }}
        onContextMenu={(e) => e.preventDefault()}
      >
        {children}
      </Button>
      <LiveKeys
        ref={keys}
        label={driveLabel}
        whole={whole === true}
        there={whole === true && there === true}
        go={type}
        touch={touch}
        armed={mods.length > 0}
        onClosed={closed}
      />
    </div>
  );
  if (!touch) return picture;
  return (
    <div className="live-touch">
      <div
        ref={frame}
        className="live-zoom"
        data-near={hand.zoom > 1 || undefined}
        style={
          {
            "--live-zoom": hand.zoom,
            // enlarged inside the same frame: the buttons under it stay where they are
            aspectRatio:
              hand.zoom > 1 && size.h > 0 ? `${size.w} / ${size.h}` : undefined,
          } as CSSProperties
        }
      >
        {picture}
      </div>
      <KeyBoard
        open={typing}
        mods={mods}
        whole={whole}
        mac={mac}
        show={() => {
          setTyping(true);
          typeAt(hand.spot.current);
        }}
        hide={() => keys.current?.close()}
        hold={(mod) => {
          keys.current?.open();
          setMods((now) => toggled(now, mod));
        }}
        press={(key) => {
          keys.current?.open();
          type({ type: "key", key, mods: [] });
        }}
      />
      {typing ? null : (
        <LivePad hand={hand} size={size} drive={go} whole={whole} mac={mac} />
      )}
    </div>
  );
}
