/** Whether a chat keeps showing its newest text as it grows, decided at every scroll. */

/** How close to the bottom counts as "following" the newest text. */
const FOLLOW_PX = 160;
/** After the person scrolled up: how close to the bottom takes following back. */
const NEAR_PX = 8;

/** Where the view is: how far down, and the furthest it can go. */
export type Place = { top: number; max: number };

/**
 * Scrolling up, however slowly, lets go of the newest text; only the bottom
 * takes it back. When the chat got shorter (a line above the box folded, the
 * waiting dots left) the browser moves the view up by itself: that is not the
 * person, and the chat goes on following.
 */
export function followsAfter(following: boolean, was: Place, now: Place) {
  const up = now.top < was.top - 1;
  if (up && now.max >= was.max) return false;
  const gap = now.max - now.top;
  return gap < (following ? FOLLOW_PX : NEAR_PX) ? true : following;
}
