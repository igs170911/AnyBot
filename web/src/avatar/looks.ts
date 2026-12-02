/** Eight ready-made looks: samples for the gallery and the editor's 「試試看」 row. */
import type { FaceData } from "./face";

export type Look = { name: string; face: FaceData };

const f = (o: Omit<FaceData, "accessory">): FaceData => ({
  accessory: null,
  ...o,
});

export const LOOKS: Look[] = [
  {
    name: "街頭滑板",
    face: f({
      shape: "squircle",
      color: "#ff2fb9",
      pattern: { kind: "drip", color: "#1d1a17" },
      eyes: "cool",
      mouth: "grin",
      worn: {
        head: { item: "capback" },
        face: { item: "shades" },
        neck: { item: "chain" },
        hand: { item: "skate" },
      },
    }),
  },
  {
    name: "霓虹夜店",
    face: f({
      shape: "cat",
      color: "#9d4dff",
      pattern: { kind: "gradient", color: "#00e5ff" },
      eyes: "star",
      mouth: "open",
      worn: {
        face: { item: "shutter", c1: "#39ff14" },
        neck: { item: "chain" },
        hand: { item: "mic" },
      },
    }),
  },
  {
    name: "果凍半透明",
    face: f({
      shape: "blob",
      color: "#00e5ff",
      alpha: 55,
      eyes: "happy",
      mouth: "cat",
      blush: "#ff8fab",
      worn: {
        head: { item: "pom", c1: "#ff2fb9", c2: "#d6209b" },
        hand: { item: "boba" },
      },
    }),
  },
  {
    name: "迷彩工裝",
    face: f({
      shape: "squircle",
      color: "#8a9a5b",
      pattern: { kind: "camo" },
      eyes: "cool",
      mouth: "flat",
      worn: {
        head: { item: "bucket" },
        neck: { item: "padlock" },
        back: { item: "backpack", c1: "#3d4a2a" },
      },
    }),
  },
  {
    name: "全息貼紙",
    face: f({
      shape: "gem",
      color: "#e9e4ff",
      pattern: { kind: "holo" },
      eyes: "heart",
      mouth: "smile",
      worn: { face: { item: "earring" }, back: { item: "wings" } },
    }),
  },
  {
    name: "塗鴉噴漆",
    face: f({
      shape: "ghost",
      color: "#f4f1ea",
      pattern: { kind: "sticker" },
      eyes: "wink",
      mouth: "tongue",
      worn: {
        head: { item: "durag", c1: "#e63946" },
        hand: { item: "spray" },
      },
    }),
  },
  {
    name: "暗黑口罩",
    face: f({
      shape: "hex",
      color: "#2b2b2b",
      eyes: "x",
      mouth: "none",
      worn: {
        face: { item: "mask", c1: "#111111" },
        neck: { item: "hood", c1: "#444444" },
        head: { item: "mohawk", c1: "#ff2fb9" },
      },
    }),
  },
  {
    name: "格紋學院",
    face: f({
      shape: "egg",
      color: "#cb997e",
      pattern: { kind: "check" },
      eyes: "sleepy",
      mouth: "o",
      worn: {
        head: { item: "capback", c1: "#2a9d8f" },
        face: { item: "nosering" },
      },
    }),
  },
];
