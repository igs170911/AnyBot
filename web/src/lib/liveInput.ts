/** A point in the picture the person sees: `w`×`h` is the size the server gave the picture, so the server can scale it. */
export type LivePoint = { x: number; y: number; w: number; h: number };

/** One thing the person did in a live view (FR-br-14, FR-scr-15); the server turns it into mouse and keys. */
export type LiveInput =
  | ({
      type: "move";
      /** The buttons held (1 left, 2 right, 4 middle), so a drag is a drag. */
      buttons: number;
    } & LivePoint)
  | ({
      type: "down" | "up";
      button: "left" | "right" | "middle";
      /** 1 for a click, 2 for the second press of a double click. */
      count: number;
      mods: string[];
    } & LivePoint)
  | ({
      type: "wheel";
      dx: number;
      dy: number;
      /** On a screen: `dx` and `dy` are pixels (a touchpad), not notches of 100. */
      fine?: boolean;
      /** On a screen: Ctrl and the wheel zoom. */
      mods?: string[];
    } & LivePoint)
  | { type: "nav"; op: "back" | "forward" | "reload" }
  | { type: "nav"; op: "go"; url: string }
  | { type: "tab"; op: "switch" | "close"; id: string }
  | {
      type: "key";
      key: string;
      mods: string[];
      /** On a screen: which key of the keyboard it is; the key stays down there while `held` names it. */
      code?: string;
      /** On a screen: for the input method of that computer, which makes the words. */
      there?: boolean;
    }
  /** On a screen: that computer goes to its next input method. */
  | { type: "ime" }
  /** On a screen: all that is still down. What is not named, or not told for a while, is let go. */
  | { type: "held"; codes: string[]; mods: string[]; buttons: number }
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
  /** AltGr makes characters (`@`, `€`), though Windows tells it as Ctrl and Alt. */
  altGraph?: boolean;
}): Extract<LiveInput, { type: "key" | "text" }> | null {
  if (e.isComposing || QUIET.has(e.key)) return null;
  if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "v") return null;
  const shortcut = (e.ctrlKey || e.altKey || e.metaKey) && !e.altGraph;
  if ([...e.key].length === 1 && !shortcut)
    return { type: "text", text: e.key };
  return { type: "key", key: e.key, mods: modsOf(e) };
}

/** The characters of a US keyboard, plain and with Shift, by the place of the key. */
const US: Record<string, string> = {
  Backquote: "`~",
  Minus: "-_",
  Equal: "=+",
  BracketLeft: "[{",
  BracketRight: "]}",
  Backslash: "\\|",
  Semicolon: ";:",
  Quote: "'\"",
  Comma: ",<",
  Period: ".>",
  Slash: "/?",
  Space: "  ",
};

/** The key at `code`, whatever the input method here makes of it. */
function usKey(code: string, shift: boolean): string | undefined {
  const at = shift ? 1 : 0;
  const letter = /^Key([A-Z])$/.exec(code)?.[1];
  if (letter) return shift ? letter : letter.toLowerCase();
  const digit = /^Digit([0-9])$/.exec(code)?.[1];
  if (digit) return shift ? ")!@#$%^&*("[Number(digit)] : digit;
  return US[code]?.[at];
}

/**
 * What a key press is for a screen whose own input method makes the words: a character is the key it is on, so
 * that input method gets it, and what the input method of this computer would make of it does not matter.
 */
export function keyThere(e: {
  key: string;
  code: string;
  ctrlKey: boolean;
  altKey: boolean;
  shiftKey: boolean;
  metaKey: boolean;
}): Extract<LiveInput, { type: "key" }> | null {
  const plain = /^[ -~]$/.test(e.key);
  const taken = [...e.key].length === 1 || QUIET.has(e.key);
  const key = (!plain && taken && usKey(e.code, e.shiftKey)) || e.key;
  if (QUIET.has(key)) return null;
  if ((e.ctrlKey || e.metaKey) && key.toLowerCase() === "v") return null;
  const mods = modsOf(e);
  if ([...key].length === 1 && !(e.ctrlKey || e.altKey || e.metaKey))
    return { type: "key", key, mods: [], there: true };
  return { type: "key", key, mods };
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

/** A notch of a mouse wheel, as the server counts it. */
const NOTCH = 100;
/** What a browser says for a notch in the old `wheelDelta`, whatever `delta` it makes of it. */
const WHEEL_DELTA = 120;

type Wheel = {
  deltaX: number;
  deltaY: number;
  deltaMode: number;
  wheelDeltaX?: number;
  wheelDeltaY?: number;
};

/**
 * A wheel turn on a screen: a mouse in whole notches, so one notch here is one notch there whatever the
 * browser scrolls for it, and a touchpad in its own pixels (`fine`).
 */
export function wheelTurn(
  e: Wheel,
  pageHeight: number,
): { dx: number; dy: number; fine: boolean } {
  const notches = (delta: number, old: number | undefined) => {
    if (delta === 0) return 0;
    // on a Mac a touchpad says three times its pixels: 40 of them are not a notch
    const whole = old && old % WHEEL_DELTA === 0 && old !== -3 * delta;
    return whole ? -old / WHEEL_DELTA : null;
  };
  if (e.deltaMode === 1) {
    const way = (lines: number) => Math.sign(lines) * NOTCH;
    const by = (lines: number) =>
      Math.abs(lines) < 3 ? way(lines) : (lines / 3) * NOTCH;
    return { dx: by(e.deltaX), dy: by(e.deltaY), fine: false };
  }
  const across = notches(e.deltaX, e.wheelDeltaX);
  const down = notches(e.deltaY, e.wheelDeltaY);
  if (e.deltaMode === 0 && across !== null && down !== null && (across || down))
    return { dx: across * NOTCH, dy: down * NOTCH, fine: false };
  return { ...wheelPixels(e, pageHeight), fine: true };
}
