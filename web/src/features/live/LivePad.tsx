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
  Scissors,
  TextSelect,
  Undo2,
  X,
  ZoomIn,
  ZoomOut,
} from "lucide-react";
import { useT } from "../../i18n";
import type { LiveInput } from "../../lib/liveInput";
import { Segmented } from "../../ui/Segmented";
import { PadButton } from "./PadButton";
import { type Hand, type TouchAct, ZOOMED } from "./useTouch";
import "./livePad.css";

/** How much of the picture one press of 「往下捲」 scrolls, and what a screen is told for it (notches of 100). */
const SCROLL_PART = 0.6;
const SCREEN_SCROLL = 300;

/**
 * Under the picture on a touch screen: what a finger does on it, and the keys used most. Everything is in sight, one press each; the first press takes the picture over like a touch on it.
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
