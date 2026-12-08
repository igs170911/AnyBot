export type KeyInfo = {
  key: string;
  shiftKey: boolean;
  metaKey: boolean;
  ctrlKey: boolean;
  isComposing: boolean;
};

/** What a key press in the input should do. */
export type KeyAction = "send" | "alt" | "none";

/**
 * Enter sends on a desktop; Shift+Enter is a new line; Enter while an IME is
 * composing does nothing; on a touch device Enter is a new line. Ctrl or
 * Cmd with Enter sends the other way (see [`sendMode`]).
 */
export function keyAction(e: KeyInfo, touch: boolean): KeyAction {
  if (e.key !== "Enter" || e.isComposing) return "none";
  if (e.metaKey || e.ctrlKey) return "alt";
  if (touch || e.shiftKey) return "none";
  return "send";
}

/**
 * How a message goes. While the Bot works, the plain way interjects at once
 * (it reads it at its next step, or stops writing and answers it); the other
 * way waits for the turn to end. When the Bot is idle both just send.
 */
export function sendMode(
  act: "send" | "alt",
  running: boolean,
): "queue" | "now" {
  if (!running) return "queue";
  return act === "send" ? "now" : "queue";
}

export function isTouchDevice(): boolean {
  return window.matchMedia("(pointer: coarse)").matches;
}
