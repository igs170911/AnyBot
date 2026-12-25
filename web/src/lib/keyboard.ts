/**
 * The phone's on-screen keyboard. Android shrinks the page for it (`interactive-widget` in
 * index.html). An iPhone lays it over the page and pushes the whole page up, again at every key,
 * so the screen jumps: here the page's frame ends at the keyboard instead (`--kb`, theme.css) and
 * a push is taken back.
 */

/** Less than this is not a keyboard: the browser's own bars, or what iOS leaves after closing one. */
const BARS_PX = 60;

/** How many px of the page the keyboard covers; zooming in with two fingers is not a keyboard. */
export function covered(
  page: number,
  seen: { height: number; scale: number },
): number {
  const px = Math.round(page - seen.height * seen.scale);
  return px > BARS_PX ? px : 0;
}

let kb = 0;

/** The window height that is not under the keyboard. */
export function seenHeight(): number {
  return kb > 0
    ? document.documentElement.clientHeight - kb
    : window.innerHeight;
}

/** Keep the frame above the keyboard from now on; returns how to stop. */
export function watchKeyboard(): () => void {
  const seen = window.visualViewport;
  if (!seen) return () => {};
  const root = document.documentElement;
  const look = () => {
    // login and first setup are plain scrolling pages: the browser brings the field into view there
    const framed = document.querySelector(".app") !== null;
    const now = framed ? covered(root.clientHeight, seen) : 0;
    const opened = now > kb;
    if (now !== kb) {
      kb = now;
      root.style.setProperty("--kb", `${kb}px`);
    }
    // the frame got shorter: a field low on a page is under its edge now
    const field = document.activeElement;
    if (opened && field?.matches("input, textarea"))
      field.scrollIntoView({ block: "nearest" });
    const pushed = window.scrollY > 0 || seen.offsetTop > 0;
    if (framed && pushed && Math.abs(seen.scale - 1) < 0.01)
      window.scrollTo(0, 0);
  };
  seen.addEventListener("resize", look);
  seen.addEventListener("scroll", look);
  window.addEventListener("scroll", look);
  look();
  return () => {
    seen.removeEventListener("resize", look);
    seen.removeEventListener("scroll", look);
    window.removeEventListener("scroll", look);
    kb = 0;
    root.style.removeProperty("--kb");
  };
}
