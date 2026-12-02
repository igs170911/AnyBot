/** Eight ready-made looks: samples for the gallery and the editor's 「試試看」 row. */
import type { FaceData } from "./face";

export type Look = { id: string; face: FaceData };

const f = (o: Omit<FaceData, "accessory">): FaceData => ({
  accessory: null,
  ...o,
});

export const LOOKS: Look[] = [
  {
    id: "street",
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
    id: "neon",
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
    id: "jelly",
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
    id: "camo",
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
    id: "holo",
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
    id: "graffiti",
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
    id: "darkmask",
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
    id: "plaid",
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
