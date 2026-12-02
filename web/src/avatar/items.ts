/** Wearable items: five slots, each item either ASCII pixel art or an old hand-drawn accessory. */

export const SLOTS = ["head", "face", "neck", "hand", "back"] as const;
export type Slot = (typeof SLOTS)[number];

/** Where an item's art is anchored on the body. */
export type Anchor = "top" | "eye" | "mouth" | "neck" | "hand" | "back";

export type ItemDef = {
  id: string;
  slot: Slot;
  /** Main colour, and second colour (default: darker main). */
  c1: string;
  c2?: string;
  /** ASCII art: # main, = second, + light, - dark, w white, k ink, g gold, y yellow, r red, b blue, . empty. */
  art?: string[];
  at?: Anchor;
  /** Horizontal shift from centred. */
  dx?: number;
  /** Vertical shift from the anchor row. */
  dy?: number;
  /** The art is the left half; the right is its mirror (wings). */
  mirror?: boolean;
  /** Only draw over the body (shades, masks). */
  clip?: boolean;
  /** Drawn by the first version's code, in its fixed colours. */
  legacy?: boolean;
  /** Drawn by custom code (earring). */
  custom?: boolean;
};

const old = (id: string, slot: Slot, c1: string): ItemDef => ({
  id,
  slot,
  c1,
  legacy: true,
});

export const ITEMS: ItemDef[] = [
  // head: first version
  old("antenna", "head", "#e0567a"),
  old("tophat", "head", "#2b2620"),
  old("bow", "head", "#e0567a"),
  old("leaf", "head", "#4a9a4a"),
  old("headphones", "head", "#333333"),
  old("crown", "head", "#f2c14e"),
  old("beanie", "head", "#3a6fd8"),
  old("halo", "head", "#f2c14e"),
  old("flower", "head", "#ff9fb2"),
  old("horns", "head", "#f1e6d2"),
  old("cap", "head", "#e0567a"),
  // head: street
  {
    id: "capback",
    slot: "head",
    c1: "#1d1a17",
    c2: "#ff4d6d",
    at: "top",
    art: [
      "...########...",
      "..##########..",
      "==############",
      ".============.",
    ],
  },
  {
    id: "bucket",
    slot: "head",
    c1: "#6f7560",
    art: [
      "....########....",
      "...##########...",
      "...#========#...",
      "################",
      ".--..........--.",
    ],
    at: "top",
  },
  {
    id: "pom",
    slot: "head",
    c1: "#ff7a00",
    c2: "#e65c00",
    at: "top",
    art: [
      ".....ww.....",
      "....wwww....",
      "..########..",
      ".##########.",
      ".#=#=#=#=#=.",
      "============",
    ],
  },
  {
    id: "durag",
    slot: "head",
    c1: "#9b5cf6",
    at: "top",
    art: [
      "...######.....",
      "..########....",
      ".##########...",
      ".###########==",
      "............=.",
    ],
  },
  {
    id: "bandana",
    slot: "head",
    c1: "#e63946",
    c2: "#ffffff",
    at: "top",
    art: [
      "...##########...",
      "..############..",
      ".##############.",
      ".#=#=#=#=#=#=#=.",
    ],
  },
  {
    id: "mohawk",
    slot: "head",
    c1: "#5cff3a",
    at: "top",
    art: ["..++..", ".####.", ".####.", "######", ".####."],
  },
  // face
  old("glasses", "face", "#2b2620"),
  {
    id: "shades",
    slot: "face",
    c1: "#1d1a17",
    at: "eye",
    dy: -1,
    clip: true,
    art: ["############", ".#+##..#+##.", "..##....##.."],
  },
  {
    id: "shutter",
    slot: "face",
    c1: "#f4f4f4",
    at: "eye",
    dy: -1,
    clip: true,
    art: ["############", "#.#.#..#.#.#", "############"],
  },
  {
    id: "mask",
    slot: "face",
    c1: "#1d1a17",
    at: "mouth",
    dy: -1,
    clip: true,
    art: [".##########.", "############", "#####==#####", ".##########."],
  },
  {
    id: "nosering",
    slot: "face",
    c1: "#f5c542",
    at: "mouth",
    dy: -1,
    art: ["##", ".#"],
  },
  {
    id: "earring",
    slot: "face",
    c1: "#f5c542",
    custom: true,
  },
  // neck
  old("scarf", "neck", "#d04a5a"),
  {
    id: "chain",
    slot: "neck",
    c1: "#f5c542",
    at: "neck",
    art: ["#........#", ".#......#.", "..######..", "....##....", "....++...."],
  },
  {
    id: "padlock",
    slot: "neck",
    c1: "#1d1a17",
    c2: "#f5c542",
    at: "neck",
    art: [
      "#........#",
      ".#......#.",
      "..######..",
      "...#==#...",
      "...====...",
      "...=kk=...",
    ],
  },
  {
    id: "hood",
    slot: "neck",
    c1: "#6b7280",
    at: "neck",
    dx: -2,
    art: [
      "#..................#",
      "##................##",
      ".##################.",
    ],
  },
  // hand
  {
    id: "skate",
    slot: "hand",
    c1: "#ff2fb9",
    c2: "#00e5ff",
    at: "hand",
    dx: -2,
    art: ["#########", "=========", ".kk...kk."],
  },
  {
    id: "spray",
    slot: "hand",
    c1: "#00e5ff",
    at: "hand",
    dx: 1,
    art: ["..w.", ".kk.", ".##.", ".##.", ".==.", ".##."],
  },
  {
    id: "boba",
    slot: "hand",
    c1: "#d9b38c",
    at: "hand",
    dx: 1,
    art: [".k...", "wwww.", "+##+.", "+##+.", "+==+.", "+kk+.", ".++.."],
  },
  {
    id: "mic",
    slot: "hand",
    c1: "#3a3a44",
    at: "hand",
    dx: 1,
    art: [".kk.", "kwwk", ".kk.", "..#.", "..#.", "..#."],
  },
  {
    id: "phone",
    slot: "hand",
    c1: "#2b2b33",
    at: "hand",
    dx: 1,
    art: ["####", "#bb#", "#bb#", "#bw#", "#bb#", "####"],
  },
  {
    id: "controller",
    slot: "hand",
    c1: "#7c3aed",
    at: "hand",
    dx: 0,
    art: [".######.", "#k#..wr#", "########", "##....##"],
  },
  // back
  {
    id: "backpack",
    slot: "back",
    c1: "#e63946",
    at: "back",
    art: ["####", "####", "=###", "####", "####"],
  },
  {
    id: "wings",
    slot: "back",
    c1: "#ffffff",
    at: "back",
    mirror: true,
    art: ["#....", "##...", "###..", "####.", ".####", "..##."],
  },
];

export const SLOT_ITEMS: Record<Slot, string[]> = {
  head: [],
  face: [],
  neck: [],
  hand: [],
  back: [],
};
for (const it of ITEMS) SLOT_ITEMS[it.slot].push(it.id);

export const itemDef = (id: string): ItemDef | undefined =>
  ITEMS.find((i) => i.id === id);

/** The old single accessories, in the slot each one now lives in. */
export const LEGACY_SLOT: Record<string, Slot> = Object.fromEntries(
  ITEMS.filter((i) => i.legacy).map((i) => [i.id, i.slot]),
);
