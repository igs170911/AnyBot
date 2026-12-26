import {
  ArrowDown,
  ArrowLeft,
  ArrowRight,
  ArrowUp,
  Keyboard,
  KeyboardOff,
} from "lucide-react";
import { useT } from "../../i18n";
import type { Mod } from "../../lib/stickyMods";
import { Button } from "../../ui/Button";
import { PadButton } from "./PadButton";
import "./livePad.css";

const ARROWS = [
  ["ArrowLeft", ArrowLeft],
  ["ArrowUp", ArrowUp],
  ["ArrowDown", ArrowDown],
  ["ArrowRight", ArrowRight],
] as const;

/**
 * Right under the picture on a touch screen: 「鍵盤」 opens the phone's own keyboard, and what is typed on it goes
 * straight there. While it is open, the keys a phone has not stand above it; Ctrl, Alt, Shift and Win are held for
 * the next key.
 */
export function KeyBoard({
  open,
  mods,
  whole,
  mac,
  show,
  hide,
  hold,
  press,
}: {
  open: boolean;
  mods: readonly Mod[];
  /** The picture is a whole screen: it has a Win key. */
  whole?: boolean;
  mac?: boolean;
  show: () => void;
  hide: () => void;
  hold: (mod: Mod) => void;
  press: (key: string) => void;
}) {
  const t = useT();
  if (!open)
    return (
      <div className="live-board">
        <Button className="live-board-open" onClick={show}>
          <Keyboard size={18} aria-hidden="true" />
          {t("threads.live.pad.keys")}
        </Button>
      </div>
    );
  const held = (mod: Mod, label: string) => (
    <PadButton
      label={label}
      on={mods.includes(mod)}
      onPress={() => hold(mod)}
    />
  );
  return (
    <section
      className="live-board"
      data-open
      aria-label={t("threads.live.pad.keys")}
    >
      <PadButton label="Esc" onPress={() => press("Escape")} />
      <PadButton label="Tab" onPress={() => press("Tab")} />
      {held("ctrl", mac ? "Control" : "Ctrl")}
      {held("alt", mac ? "Option" : "Alt")}
      {held("shift", "Shift")}
      {whole ? (
        held("meta", mac ? "Cmd" : "Win")
      ) : (
        <PadButton label="Enter" onPress={() => press("Enter")} />
      )}
      {ARROWS.map(([name, icon]) => (
        <PadButton
          key={name}
          repeat
          icon={icon}
          label={t(`threads.live.pad.${name}`)}
          onPress={() => press(name)}
        />
      ))}
      <PadButton repeat label="Del" onPress={() => press("Delete")} />
      <PadButton
        icon={KeyboardOff}
        label={t("threads.live.pad.hide")}
        onPress={hide}
      />
    </section>
  );
}
