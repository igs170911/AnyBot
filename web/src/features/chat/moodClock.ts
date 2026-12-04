import type { FaceMood } from "./chatState";

/** How long the "done" face stays after a reply finishes. */
export const DONE_MS = 10_000;

/**
 * What the face shows. "done" only counts for a reply that finished while the
 * thread was open, and only for `DONE_MS`; a thread opened with an old reply
 * starts idle. "fail" stays as long as it is the last outcome.
 */
export class MoodClock {
  private shown: FaceMood = "idle";
  private raw: FaceMood | null = null;
  private timer: ReturnType<typeof setTimeout> | undefined;

  constructor(private readonly onChange: (m: FaceMood) => void) {}

  update(next: FaceMood) {
    const before = this.raw;
    this.raw = next;
    if (next === "done") {
      if (before === "think" || before === "type" || before === "screen")
        this.show("done", true);
      else if (before === null) this.show("idle", false);
      return;
    }
    this.show(next, false);
  }

  stop() {
    clearTimeout(this.timer);
  }

  private show(m: FaceMood, timed: boolean) {
    clearTimeout(this.timer);
    if (timed) this.timer = setTimeout(() => this.show("idle", false), DONE_MS);
    if (m !== this.shown) {
      this.shown = m;
      this.onChange(m);
    }
  }
}
