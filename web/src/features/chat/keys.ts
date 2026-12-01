export type KeyInfo = {
  key: string;
  shiftKey: boolean;
  metaKey: boolean;
  ctrlKey: boolean;
  isComposing: boolean;
};

/** What a key press in the input should do. */
export type KeyAction = "send" | "interject" | "none";

/**
 * Enter sends on a desktop; Shift+Enter is a new line; Enter while an IME is
 * composing does nothing; on a touch device Enter is a new line. Ctrl or
 * Cmd with Enter interjects at once.
 */
export function keyAction(e: KeyInfo, touch: boolean): KeyAction {
  if (e.key !== "Enter" || e.isComposing) return "none";
  if (e.metaKey || e.ctrlKey) return "interject";
  if (touch || e.shiftKey) return "none";
  return "send";
}

export function isTouchDevice(): boolean {
  return window.matchMedia("(pointer: coarse)").matches;
}
