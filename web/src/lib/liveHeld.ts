import type { LiveInput } from "./liveInput";

/** How often a screen is told what is still down: a few times within the quarter second it waits for it. */
const TELL_EVERY_MS = 80;

type Key = { key: string; code: string };

/**
 * What the person holds down on a live screen. The screen keeps a key, a modifier or a button down only while it
 * is told so (INV-live-9), so a line that breaks or a window that loses the keyboard never leaves one stuck.
 */
export class Held {
  private codes = new Set<string>();
  private mods: string[] = [];
  private buttons = 0;
  private timer: ReturnType<typeof setInterval> | undefined;

  constructor(private readonly tell: (input: LiveInput) => void) {}

  /** `input` was sent: what it leaves down is told again and again. */
  sent(input: LiveInput, buttons: number) {
    this.buttons = buttons;
    if (input.type === "key" && input.code) {
      this.codes.add(input.code);
      this.mods = input.mods;
    } else if (input.type === "down" || input.type === "up") {
      this.mods = input.mods;
    } else if (input.type === "text") {
      this.mods = [];
    }
    if (!this.any()) return this.rest();
    this.timer ??= setInterval(() => this.now(), TELL_EVERY_MS);
  }

  /** A key came up, and `mods` are what is held of the modifiers now. */
  up(e: Key, mods: string[]) {
    if (!this.any()) return;
    // a Mac does not tell the release of a key while Command is down
    if (e.key === "Meta") this.codes.clear();
    this.codes.delete(e.code);
    this.mods = this.mods.filter((m) => mods.includes(m));
    this.now();
  }

  /** Nothing is held any more (the window lost the keyboard, the picture is closed). */
  drop() {
    if (!this.any()) return;
    this.codes.clear();
    this.mods = [];
    this.buttons = 0;
    this.now();
  }

  private any(): boolean {
    return this.codes.size > 0 || this.mods.length > 0 || this.buttons > 0;
  }

  private now() {
    if (!this.any()) this.rest();
    this.tell({
      type: "held",
      codes: [...this.codes],
      mods: this.mods,
      buttons: this.buttons,
    });
  }

  private rest() {
    clearInterval(this.timer);
    this.timer = undefined;
  }
}
