import type { Slot } from "./items";

/** Body colour of the stand-in face that item thumbnails are drawn on. */
export const MANNEQUIN = "#ece7df";

/** Colour variants offered after the plain items: [item, main colour, second colour, name]. */
export const VARIANTS: Record<
  Slot,
  [string, string, string | undefined, string][]
> = {
  head: [
    ["pom", "#39ff14", "#2bd10f", "毛帽・螢光"],
    ["bucket", "#ff2fb9", undefined, "漁夫・粉"],
    ["durag", "#1d1a17", undefined, "頭巾・黑"],
    ["mohawk", "#ff2fb9", undefined, "莫西干・粉"],
    ["capback", "#f4f1ea", "#1d1a17", "球帽・白"],
    ["pom", "#2a9d8f", "#1f776c", "毛帽・綠"],
    ["bucket", "#f5c542", undefined, "漁夫・黃"],
  ],
  face: [
    ["shades", "#ff2fb9", undefined, "墨鏡・粉"],
    ["shutter", "#39ff14", undefined, "百葉・螢光"],
    ["mask", "#f4f1ea", undefined, "口罩・白"],
    ["nosering", "#c8ced6", undefined, "鼻環・銀"],
    ["earring", "#c8ced6", undefined, "耳環・銀"],
  ],
  neck: [
    ["chain", "#c8ced6", undefined, "銀鍊"],
    ["hood", "#ff2fb9", undefined, "連帽・粉"],
    ["padlock", "#f4f1ea", "#c8ced6", "鎖頭・白"],
    ["scarf", "#2a9d8f", undefined, "圍巾・綠"],
  ],
  hand: [
    ["skate", "#39ff14", "#1d1a17", "滑板・綠"],
    ["spray", "#ff2fb9", undefined, "噴漆・粉"],
    ["boba", "#8fbf7a", undefined, "抹茶珍奶"],
    ["mic", "#f5c542", undefined, "金麥克風"],
    ["controller", "#e63946", undefined, "手把・紅"],
  ],
  back: [
    ["backpack", "#1d1a17", undefined, "背包・黑"],
    ["wings", "#1d1a17", undefined, "翅膀・黑"],
    ["wings", "#ff9fb2", undefined, "翅膀・粉"],
    ["backpack", "#f5c542", undefined, "背包・黃"],
  ],
};
