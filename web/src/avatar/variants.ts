import type { Slot } from "./items";

/** Body colour of the stand-in face that item thumbnails are drawn on. */
export const MANNEQUIN = "#ece7df";

/** Colour variants offered after the plain items: [item, main colour, second colour]. */
export const VARIANTS: Record<Slot, [string, string, string | undefined][]> = {
  head: [
    ["pom", "#39ff14", "#2bd10f"],
    ["bucket", "#ff2fb9", undefined],
    ["durag", "#1d1a17", undefined],
    ["mohawk", "#ff2fb9", undefined],
    ["capback", "#f4f1ea", "#1d1a17"],
    ["pom", "#2a9d8f", "#1f776c"],
    ["bucket", "#f5c542", undefined],
  ],
  face: [
    ["shades", "#ff2fb9", undefined],
    ["shutter", "#39ff14", undefined],
    ["mask", "#f4f1ea", undefined],
    ["nosering", "#c8ced6", undefined],
    ["earring", "#c8ced6", undefined],
  ],
  neck: [
    ["chain", "#c8ced6", undefined],
    ["hood", "#ff2fb9", undefined],
    ["padlock", "#f4f1ea", "#c8ced6"],
    ["scarf", "#2a9d8f", undefined],
  ],
  hand: [
    ["skate", "#39ff14", "#1d1a17"],
    ["spray", "#ff2fb9", undefined],
    ["boba", "#8fbf7a", undefined],
    ["mic", "#f5c542", undefined],
    ["controller", "#e63946", undefined],
  ],
  back: [
    ["backpack", "#1d1a17", undefined],
    ["wings", "#1d1a17", undefined],
    ["wings", "#ff9fb2", undefined],
    ["backpack", "#f5c542", undefined],
  ],
};
