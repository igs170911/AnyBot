import type { LucideIcon } from "lucide-react";
import { useEffect, useRef } from "react";
import { Button } from "../../ui/Button";
import "./livePad.css";

/** A button held down does it again: after this long, then this often. */
const AGAIN_AFTER_MS = 450;
const AGAIN_EVERY_MS = 120;

/** One button under the picture. It never takes the keyboard away from what is being typed. */
export function PadButton({
  icon: Icon,
  label,
  onPress,
  repeat,
  on,
}: {
  icon?: LucideIcon;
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
      onMouseDown={(e) => e.preventDefault()}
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
      {Icon ? <Icon size={18} aria-hidden="true" /> : null}
      <span>{label}</span>
    </Button>
  );
}
