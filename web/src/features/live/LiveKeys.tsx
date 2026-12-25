import {
  type CSSProperties,
  type Ref,
  useImperativeHandle,
  useRef,
  useState,
} from "react";
import { composing as imeKey } from "../../lib/ime";
import { keyInput, keyThere, type LiveInput } from "../../lib/liveInput";
import { ownsAllKeys } from "../../lib/useFullscreen";
import { TextArea } from "../../ui/TextArea";

export type KeysHandle = {
  /** The picture (`box`) was pressed at `at`: the words being made are done, and the next ones are shown there. */
  press: (
    at: { clientX: number; clientY: number },
    box: { left: number; top: number; width: number },
  ) => void;
};

/** How wide the words being made may be beside the place that was pressed. */
const ROOM_PX = 240;

/**
 * The keyboard of the picture: a text box nobody sees, so the page gets keys, input methods and pastes. Words an
 * input method is still making are seen beside the place that was pressed last. With `there` it takes no text:
 * the input method here is out of it, and each key goes to the one of that computer.
 */
export function LiveKeys({
  ref,
  label,
  whole,
  there,
  go,
}: {
  ref: Ref<KeysHandle>;
  label: string;
  /** The picture is a whole screen, not a page. */
  whole: boolean;
  there: boolean;
  go: (input: LiveInput) => void;
}) {
  const box = useRef<HTMLTextAreaElement>(null);
  const composing = useRef(false);
  const words = useRef("");
  /** The only key pressed since it went down: Meta let go opens the start menu there, Shift is 中／英. */
  const alone = useRef("");
  const [making, setMaking] = useState(false);
  const [spot, setSpot] = useState({ x: 0, y: 0 });

  /** Text came in (an input method, a paste, a keyboard with no key names): it is sent, and the box is empty again. */
  const typed = (text: string) => {
    if (box.current) box.current.value = "";
    if (text) go({ type: "text", text });
  };
  /** The words are done: sent once, whether the input method says so or a press ended them. */
  const done = (text: string) => {
    if (!composing.current) return;
    composing.current = false;
    setMaking(false);
    typed(text);
  };
  useImperativeHandle(ref, () => ({
    press: (at, r) => {
      alone.current = "";
      if (composing.current) {
        // the input method hands its words over when the box loses the keyboard
        box.current?.blur();
        done(words.current);
      }
      const x = Math.min(at.clientX - r.left, r.width - ROOM_PX);
      setSpot({ x: Math.max(0, x), y: Math.max(0, at.clientY - r.top) });
      box.current?.focus({ preventScroll: true });
    },
  }));
  return (
    <div
      className="live-type"
      data-making={making || undefined}
      style={{ "--x": `${spot.x}px`, "--y": `${spot.y}px` } as CSSProperties}
    >
      <TextArea
        ref={box}
        aria-label={label}
        tabIndex={-1}
        rows={1}
        readOnly={there}
        onKeyDown={(e) => {
          alone.current = e.key;
          const input = there
            ? keyThere({
                key: e.key,
                code: e.code,
                ctrlKey: e.ctrlKey,
                altKey: e.altKey,
                shiftKey: e.shiftKey,
                metaKey: e.metaKey,
              })
            : keyInput({
                key: e.key,
                ctrlKey: e.ctrlKey,
                altKey: e.altKey,
                shiftKey: e.shiftKey,
                metaKey: e.metaKey,
                isComposing: composing.current || imeKey(e),
                altGraph: e.getModifierState("AltGraph"),
              });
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
          if (!whole || e.key !== alone.current) return;
          alone.current = "";
          if (e.key === "Meta" && ownsAllKeys())
            go({ type: "key", key: "Meta", mods: [] });
          if (e.key === "Shift" && there)
            go({ type: "key", key: "Shift", mods: [], there: true });
        }}
        onCompositionStart={() => {
          composing.current = true;
          words.current = "";
          setMaking(true);
        }}
        onCompositionUpdate={(e) => {
          words.current = e.data;
        }}
        onCompositionEnd={(e) => done(e.data)}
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
