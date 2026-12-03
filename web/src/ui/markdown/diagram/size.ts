/** Canvas heights that suit a phone and a desktop. */

const PHONE = "(max-width: 600px)";

export function isPhone(): boolean {
  return typeof window.matchMedia === "function"
    ? window.matchMedia(PHONE).matches
    : false;
}

/** `want` kept between `min` and the cap for this screen. */
export function canvasHeight(want: number, min = 220): number {
  const cap = isPhone() ? 340 : 460;
  return Math.round(Math.min(cap, Math.max(min, want)));
}
