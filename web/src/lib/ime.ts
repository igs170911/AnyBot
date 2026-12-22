// Whether a key press belongs to an input method (Chinese, Japanese…) choosing a word.

type Key = { key: string; isComposing?: boolean; keyCode?: number };

/**
 * True while an IME is composing. Safari (and the Mac desktop app, which uses Safari's engine)
 * ends the composition before the Enter that confirms a word arrives, so that Enter has
 * `isComposing` false; it still carries keyCode 229, the "IME is handling this" code.
 */
export function composing(e: Key | { nativeEvent: Key }): boolean {
  const k = "nativeEvent" in e ? e.nativeEvent : e;
  return k.isComposing === true || k.keyCode === 229;
}

/** An Enter that is meant for the page, not one that confirms an IME word. */
export function isEnter(e: Key | { key: string; nativeEvent: Key }): boolean {
  return e.key === "Enter" && !composing(e);
}

/** An Escape that is meant for the page, not one that drops the word being chosen. */
export function isEscape(e: Key | { key: string; nativeEvent: Key }): boolean {
  return e.key === "Escape" && !composing(e);
}
