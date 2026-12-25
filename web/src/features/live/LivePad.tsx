import {
  AppWindow,
  ArrowDown,
  ArrowLeft,
  ArrowRight,
  ArrowRightToLine,
  ArrowUp,
  ChevronsDown,
  ChevronsUp,
  ClipboardPaste,
  Copy,
  CornerDownLeft,
  Delete,
  type LucideIcon,
  Scissors,
  TextSelect,
  Undo2,
  X,
  ZoomIn,
  ZoomOut,
} from "lucide-react";
import { type FormEvent, useEffect, useRef, useState } from "react";
import { useT } from "../../i18n";
import type { LiveInput } from "../../lib/liveInput";
import { Button } from "../../ui/Button";
import { Segmented } from "../../ui/Segmented";
import { TextField } from "../../ui/TextField";
import { type Hand, type TouchAct, ZOOMED } from "./useTouch";
import "./livePad.css";

/** A button held down does it again: after this long, then this often. */
const AGAIN_AFTER_MS = 450;
const AGAIN_EVERY_MS = 120;
/** How much of the picture one press of 「往下捲」 scrolls, and what a screen is told for it (notches of 100). */
const SCROLL_PART = 0.6;
const SCREEN_SCROLL = 300;

function PadButton({
  icon: Icon,
  label,
  onPress,
  repeat,
  on,
}: {
  icon: LucideIcon;
  label: string;
  onPress: () => void;
  /** Held down, it goes on. */
  repeat?: boolean;
  on?: boolean;
}) {
  const press = useRef(onPress);
  press.current = onPress;
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  const again = useRef(false);
  const stop = () => clearTimeout(timer.current);
  useEffect(() => () => clearTimeout(timer.current), []);
  const next = () => {
    again.current = true;
    press.current();
    timer.current = setTimeout(next, AGAIN_EVERY_MS);
  };
  return (
    <Button
      variant="secondary"
      className="live-pad-key"
      aria-pressed={on}
      onPointerDown={() => {
        again.current = false;
        if (repeat) timer.current = setTimeout(next, AGAIN_AFTER_MS);
      }}
      onPointerUp={stop}
      onPointerLeave={stop}
      onPointerCancel={stop}
      onContextMenu={(e) => e.preventDefault()}
      onClick={() => {
        // the end of a long press is not one more
        if (!again.current) onPress();
        again.current = false;
      }}
    >
      <Icon size={18} aria-hidden="true" />
      <span>{label}</span>
    </Button>
  );
}

/**
 * Under the picture on a touch screen: what a finger does on it, a box whose words are typed there, and the keys
 * a phone has not. Everything is in sight, one press each; the first press takes the picture over like a touch on it.
 */
export function LivePad({
  hand,
  size,
  drive,
  whole,
  mac,
}: {
  hand: Hand;
  size: { w: number; h: number };
  drive: (input: LiveInput) => void;
  /** The picture is a whole screen: its windows can be switched. */
  whole?: boolean;
  /** That screen is a Mac's: its shortcuts are held with Command. */
  mac?: boolean;
}) {
  const t = useT();
  const [text, setText] = useState("");
  const cmd = mac ? "meta" : "ctrl";
  const key = (name: string, mods: string[] = []) =>
    drive({ type: "key", key: name, mods });
  const scroll = (way: 1 | -1) => {
    const { w, h } = size;
    const at = hand.spot.current ?? { x: w / 2, y: h / 2, w, h };
    drive({
      type: "wheel",
      ...at,
      dx: 0,
      dy: way * (whole ? SCREEN_SCROLL : Math.round(h * SCROLL_PART)),
    });
  };
  const type = (e: FormEvent) => {
    e.preventDefault();
    if (text) drive({ type: "text", text });
    // the keyboard's own Enter on an empty box is an Enter there
    else key("Enter");
    setText("");
  };
  const acts: TouchAct[] = ["tap", "double", "right", "drag"];
  const near = hand.zoom > 1;
  return (
    <section className="live-pad" aria-label={t("threads.live.pad.label")}>
      <Segmented
        label={t("threads.live.pad.touch")}
        value={hand.act}
        options={acts.map((a) => ({
          value: a,
          label: t(`threads.live.pad.${a}`),
        }))}
        onChange={hand.setAct}
      />
      <form className="live-pad-type" onSubmit={type}>
        <TextField
          aria-label={t("threads.live.pad.type")}
          placeholder={t("threads.live.pad.type")}
          value={text}
          autoComplete="off"
          enterKeyHint="send"
          onChange={(e) => setText(e.target.value)}
        />
        <Button type="submit" variant="primary" disabled={!text}>
          {t("threads.live.pad.send")}
        </Button>
      </form>
      <div className="live-pad-keys">
        <PadButton
          repeat
          icon={ChevronsUp}
          label={t("threads.live.pad.up")}
          onPress={() => scroll(-1)}
        />
        <PadButton
          repeat
          icon={ChevronsDown}
          label={t("threads.live.pad.down")}
          onPress={() => scroll(1)}
        />
        <PadButton
          icon={near ? ZoomOut : ZoomIn}
          label={t(near ? "threads.live.pad.far" : "threads.live.pad.near")}
          on={near}
          onPress={() => hand.setZoom(near ? 1 : ZOOMED)}
        />
        <PadButton
          icon={Undo2}
          label={t("threads.live.pad.undo")}
          onPress={() => key("z", [cmd])}
        />
        <PadButton
          icon={CornerDownLeft}
          label="Enter"
          onPress={() => key("Enter")}
        />
        <PadButton
          repeat
          icon={Delete}
          label={t("threads.live.pad.erase")}
          onPress={() => key("Backspace")}
        />
        <PadButton
          icon={ArrowRightToLine}
          label="Tab"
          onPress={() => key("Tab")}
        />
        <PadButton icon={X} label="Esc" onPress={() => key("Escape")} />
        {(
          [
            ["ArrowLeft", ArrowLeft],
            ["ArrowUp", ArrowUp],
            ["ArrowDown", ArrowDown],
            ["ArrowRight", ArrowRight],
          ] as const
        ).map(([name, icon]) => (
          <PadButton
            key={name}
            repeat
            icon={icon}
            label={t(`threads.live.pad.${name}`)}
            onPress={() => key(name)}
          />
        ))}
        <PadButton
          icon={TextSelect}
          label={t("threads.live.pad.all")}
          onPress={() => key("a", [cmd])}
        />
        <PadButton
          icon={Copy}
          label={t("threads.live.pad.copy")}
          onPress={() => key("c", [cmd])}
        />
        <PadButton
          icon={ClipboardPaste}
          label={t("threads.live.pad.paste")}
          onPress={() => key("v", [cmd])}
        />
        {whole ? (
          <PadButton
            icon={AppWindow}
            label={t("threads.live.pad.window")}
            onPress={() => key("Tab", [mac ? "meta" : "alt"])}
          />
        ) : (
          <PadButton
            icon={Scissors}
            label={t("threads.live.pad.cut")}
            onPress={() => key("x", [cmd])}
          />
        )}
      </div>
    </section>
  );
}
