import { fragment, initSegment, TICKS } from "./fmp4";
import { codecOf, isIdr, isPps, isSps, kindOf, nalUnits, sizeOf } from "./h264";

/** Pictures older than this are let go of. */
const KEEP_S = 10;
/** A picture lasts until the next one, which is not there yet: as long as the one before took to come, within these. */
const SHORTEST_MS = 1000 / 120;
const LONGEST_MS = 1000;
const FIRST_MS = 16;

type Source = typeof MediaSource;

/** The browser's Media Source (iPhones have only the managed one), or nothing when it has none. */
function sourceKind(): Source | undefined {
  const w = globalThis as { ManagedMediaSource?: Source; MediaSource?: Source };
  return w.ManagedMediaSource ?? w.MediaSource;
}

export const canPlayPieces = () => sourceKind() !== undefined;

/**
 * How fast to play when `behind` seconds of pictures wait: one that waits is one the person sees late, so the
 * player hurries whenever more than about one does, and is mostly just out of pictures.
 */
export function speedFor(behind: number): number {
  if (behind > 0.3) return 8;
  if (behind > 0.06) return 2;
  return behind > 0.03 ? 1.2 : 1;
}

/** Plays a live H.264 stream given picture by picture in `el`, always the newest. Unlike WebCodecs it works on http too. */
export class MsePlayer {
  private readonly source: MediaSource;
  private readonly url: string;
  private buffer: SourceBuffer | undefined;
  private queue: Uint8Array<ArrayBuffer>[] = [];
  private described = "";
  private seq = 0;
  private at = 0;
  /** Where the last picture to start from is, in seconds. */
  private keyAt = 0;
  private cameAt = 0;
  private over = false;

  constructor(
    private readonly el: HTMLVideoElement,
    /** The browser would not play it. */
    private readonly broken: () => void,
  ) {
    const Kind = sourceKind();
    if (!Kind) throw new Error("no media source");
    this.source = new Kind();
    this.url = URL.createObjectURL(this.source);
    el.srcObject = null;
    el.disableRemotePlayback = true;
    el.src = this.url;
    el.addEventListener("error", this.fail);
  }

  private fail = () => {
    if (this.over) return;
    this.close();
    this.broken();
  };

  /** Whether it can take a picture now (the browser opens the source a moment after it is made). */
  get open(): boolean {
    return !this.over && this.source.readyState === "open";
  }

  /** The next access unit, which came `now` (ms). Before the first picture to start from there is nothing to show. */
  push(unit: Uint8Array, now: number) {
    if (!this.open) return;
    const nals = nalUnits(unit);
    const sps = nals.find(isSps);
    const pps = nals.find(isPps);
    try {
      if (sps && pps) this.describe(sps, pps);
      if (!this.buffer) return;
      const key = nals.some(isIdr);
      const gap = this.cameAt ? now - this.cameAt : FIRST_MS;
      this.cameAt = now;
      const ms = Math.min(LONGEST_MS, Math.max(SHORTEST_MS, gap));
      const lasts = Math.round((ms * TICKS) / 1000);
      if (key) this.keyAt = this.at / TICKS;
      const slices = nals.filter((n) => kindOf(n) === 1 || kindOf(n) === 5);
      this.queue.push(
        fragment(++this.seq, { nals: slices, key, at: this.at, lasts }),
      );
      this.at += lasts;
      this.feed();
    } catch {
      this.fail();
    }
  }

  /** What the pictures from here on are like: told again only when it changed (the resolution did). */
  private describe(sps: Uint8Array, pps: Uint8Array) {
    const now = `${sps}/${pps}`;
    if (now === this.described) return;
    this.described = now;
    if (!this.buffer) {
      const type = `video/mp4; codecs="${codecOf(sps)}"`;
      const buffer = this.source.addSourceBuffer(type);
      buffer.addEventListener("updateend", this.appended);
      this.buffer = buffer;
    }
    this.queue.push(initSegment(sps, pps, sizeOf(sps)));
  }

  private feed() {
    if (!this.buffer || this.buffer.updating) return;
    const next = this.queue.shift();
    if (next) this.buffer.appendBuffer(next);
  }

  private appended = () => {
    if (!this.open || !this.buffer) return;
    try {
      this.hurry();
      if (this.queue.length === 0) this.letGo(this.buffer);
      this.feed();
    } catch {
      this.fail();
    }
  };

  private hurry() {
    const { el } = this;
    const ranges = el.buffered;
    if (ranges.length === 0) return;
    const behind = ranges.end(ranges.length - 1) - el.currentTime;
    // far behind (the tab slept): go to the last picture that needs none before it
    if (behind > 1 && this.keyAt > el.currentTime) el.currentTime = this.keyAt;
    el.playbackRate = speedFor(behind);
    if (el.paused) el.play()?.catch(() => undefined);
  }

  /** Let go of old pictures, never of one that a picture still to be shown builds on. */
  private letGo(buffer: SourceBuffer) {
    const start = this.el.buffered.length > 0 ? this.el.buffered.start(0) : 0;
    const until = Math.min(this.keyAt, this.el.currentTime - KEEP_S);
    if (until > start + KEEP_S) buffer.remove(start, until);
  }

  close() {
    if (this.over) return;
    this.over = true;
    this.queue = [];
    this.el.removeEventListener("error", this.fail);
    this.buffer?.removeEventListener("updateend", this.appended);
    this.el.playbackRate = 1;
    this.el.removeAttribute("src");
    this.el.load?.();
    URL.revokeObjectURL(this.url);
  }
}
