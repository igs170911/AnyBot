/**
 * The soft two-note chime for a finished task, a question or an approval card.
 *
 * Browsers only let a page make sound after the person has touched it, so the
 * audio context is made (and resumed) inside the first click, key press or
 * touch; before that `playChime` does nothing.
 */

type AudioWindow = typeof window & { webkitAudioContext?: typeof AudioContext };

let ctx: AudioContext | null = null;

function make(): AudioContext | null {
  try {
    const w = window as AudioWindow;
    const Ctx = w.AudioContext ?? w.webkitAudioContext;
    return Ctx ? new Ctx() : null;
  } catch {
    return null;
  }
}

/** Make the audio context ready. Call it from a click, key press or touch. */
export function primeChime(): void {
  ctx ??= make();
  if (ctx && ctx.state === "suspended") void ctx.resume().catch(() => {});
}

/** Whether a gesture has already readied the sound. */
export function chimeReady(): boolean {
  return ctx !== null && ctx.state !== "closed";
}

const GESTURES = ["pointerdown", "keydown", "touchend"] as const;

/** Ready the sound at the first click, key press or touch. Returns the way to stop. */
export function primeOnFirstGesture(): () => void {
  const prime = () => {
    primeChime();
    stop();
  };
  const stop = () => {
    for (const g of GESTURES) window.removeEventListener(g, prime, true);
  };
  for (const g of GESTURES) window.addEventListener(g, prime, true);
  return stop;
}

/** One note: a quick, soft attack and a long fade, so it rings instead of beeps. */
function note(c: AudioContext, freq: number, at: number, peak: number) {
  const osc = c.createOscillator();
  const gain = c.createGain();
  osc.type = "sine";
  osc.frequency.value = freq;
  gain.gain.setValueAtTime(0.0001, at);
  gain.gain.exponentialRampToValueAtTime(peak, at + 0.02);
  gain.gain.exponentialRampToValueAtTime(0.0001, at + 0.55);
  osc.connect(gain).connect(c.destination);
  osc.start(at);
  osc.stop(at + 0.6);
}

/** E5 then A5, about a tenth of a second apart. False when the page may not make sound yet. */
export function playChime(): boolean {
  if (!ctx || ctx.state === "closed") return false;
  try {
    if (ctx.state === "suspended") void ctx.resume().catch(() => {});
    const at = ctx.currentTime + 0.02;
    note(ctx, 659.25, at, 0.1);
    note(ctx, 880, at + 0.13, 0.08);
    return true;
  } catch {
    return false;
  }
}
