/** A point in the picture the person sees: `w`×`h` is the size the server gave the picture, so the server can scale it. */
export type LivePoint = { x: number; y: number; w: number; h: number };

/** One thing the person did in a live view (FR-br-14, FR-scr-15); the server turns it into mouse and keys. */
export type LiveInput =
  | ({
      type: "move";
      /** The buttons held (bit 1 left, bit 2 right), so a drag is a drag. */
      buttons: number;
    } & LivePoint)
  | ({
      type: "down" | "up";
      button: "left" | "right";
      /** 1 for a click, 2 for the second press of a double click. */
      count: number;
      mods: string[];
    } & LivePoint)
  | ({ type: "wheel"; dx: number; dy: number } & LivePoint)
  | { type: "nav"; op: "back" | "forward" | "reload" }
  | { type: "nav"; op: "go"; url: string }
  | { type: "tab"; op: "switch" | "close"; id: string }
  | { type: "key"; key: string; mods: string[] }
  | { type: "text"; text: string };

/** The modifier keys held in an event, in a fixed order. */
export function modsOf(e: {
  ctrlKey: boolean;
  altKey: boolean;
  shiftKey: boolean;
  metaKey: boolean;
}): string[] {
  const held: [boolean, string][] = [
    [e.ctrlKey, "ctrl"],
    [e.altKey, "alt"],
    [e.shiftKey, "shift"],
    [e.metaKey, "meta"],
  ];
  return held.filter(([on]) => on).map(([, name]) => name);
}

/** Keys that are only a modifier or a lock: the person is not typing yet. */
const QUIET = new Set([
  "Shift",
  "Control",
  "Alt",
  "Meta",
  "AltGraph",
  "CapsLock",
  "NumLock",
  "ScrollLock",
  "OS",
  "Hyper",
  "Super",
  "Fn",
  "FnLock",
  "Dead",
  "Process",
  "Unidentified",
  "Compose",
]);

/**
 * What a key press is for the server, or `null` when it is not one: a modifier by itself, a key an input
 * method is handling, or the paste shortcut (the paste event brings the text). A character typed with no
 * shortcut key held is text (the server joins text typed quickly into one), any other key is a key.
 */
export function keyInput(e: {
  key: string;
  ctrlKey: boolean;
  altKey: boolean;
  shiftKey: boolean;
  metaKey: boolean;
  isComposing?: boolean;
}): LiveInput | null {
  if (e.isComposing || QUIET.has(e.key)) return null;
  if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "v") return null;
  if ([...e.key].length === 1 && !e.ctrlKey && !e.altKey && !e.metaKey)
    return { type: "text", text: e.key };
  return { type: "key", key: e.key, mods: modsOf(e) };
}

/** How many pixels a wheel line is, as Chromium scrolls one. */
const LINE_PX = 40;

/** A wheel turn in pixels: some mice and browsers tell it in lines (`deltaMode` 1) or pages (2). */
export function wheelPixels(
  e: { deltaX: number; deltaY: number; deltaMode: number },
  pageHeight: number,
): { dx: number; dy: number } {
  const unit = e.deltaMode === 1 ? LINE_PX : e.deltaMode === 2 ? pageHeight : 1;
  return { dx: e.deltaX * unit, dy: e.deltaY * unit };
}
