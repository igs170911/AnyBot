/** Wearable items: five slots, each item either ASCII pixel art or an old hand-drawn accessory. */

export const SLOTS = ["head", "face", "neck", "hand", "back"] as const;
export type Slot = (typeof SLOTS)[number];

export const SLOT_LABEL: Record<Slot, string> = {
  head: "頭上",
  face: "臉",
  neck: "脖子",
  hand: "手上",
  back: "背後",
};

/** Where an item's art is anchored on the body. */
export type Anchor = "top" | "eye" | "mouth" | "neck" | "hand" | "back";

export type ItemDef = {
  id: string;
  label: string;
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

const old = (id: string, label: string, slot: Slot, c1: string): ItemDef => ({
  id,
  label,
  slot,
  c1,
  legacy: true,
});

export const ITEMS: ItemDef[] = [
  // head: first version
  old("antenna", "天線", "head", "#e0567a"),
  old("tophat", "紳士帽", "head", "#2b2620"),
  old("bow", "蝴蝶結", "head", "#e0567a"),
  old("leaf", "葉子", "head", "#4a9a4a"),
  old("headphones", "耳機", "head", "#333333"),
  old("crown", "皇冠", "head", "#f2c14e"),
  old("beanie", "針織帽", "head", "#3a6fd8"),
  old("halo", "光環", "head", "#f2c14e"),
  old("flower", "小花", "head", "#ff9fb2"),
  old("horns", "小角", "head", "#f1e6d2"),
  old("cap", "鴨舌帽", "head", "#e0567a"),
  // head: street
  {
    id: "capback",
    label: "棒球帽",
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
    label: "漁夫帽",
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
    label: "毛帽",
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
    label: "頭巾",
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
    label: "印花頭巾",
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
    label: "莫西干",
    slot: "head",
    c1: "#5cff3a",
    at: "top",
    art: ["..++..", ".####.", ".####.", "######", ".####."],
  },
  // face
  old("glasses", "眼鏡", "face", "#2b2620"),
  {
    id: "shades",
    label: "方形墨鏡",
    slot: "face",
    c1: "#1d1a17",
    at: "eye",
    dy: -1,
    clip: true,
    art: ["############", ".#+##..#+##.", "..##....##.."],
  },
  {
    id: "shutter",
    label: "百葉墨鏡",
    slot: "face",
    c1: "#f4f4f4",
    at: "eye",
    dy: -1,
    clip: true,
    art: ["############", "#.#.#..#.#.#", "############"],
  },
  {
    id: "mask",
    label: "口罩",
    slot: "face",
    c1: "#1d1a17",
    at: "mouth",
    dy: -1,
    clip: true,
    art: [".##########.", "############", "#####==#####", ".##########."],
  },
  {
    id: "nosering",
    label: "鼻環",
    slot: "face",
    c1: "#f5c542",
    at: "mouth",
    dy: -1,
    art: ["##", ".#"],
  },
  {
    id: "earring",
    label: "耳環",
    slot: "face",
    c1: "#f5c542",
    custom: true,
  },
  // neck
  old("scarf", "圍巾", "neck", "#d04a5a"),
  {
    id: "chain",
    label: "金鍊",
    slot: "neck",
    c1: "#f5c542",
    at: "neck",
    art: ["#........#", ".#......#.", "..######..", "....##....", "....++...."],
  },
  {
    id: "padlock",
    label: "鎖頭鍊",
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
    label: "連帽領",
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
    label: "滑板",
    slot: "hand",
    c1: "#ff2fb9",
    c2: "#00e5ff",
    at: "hand",
    dx: -2,
    art: ["#########", "=========", ".kk...kk."],
  },
  {
    id: "spray",
    label: "噴漆罐",
    slot: "hand",
    c1: "#00e5ff",
    at: "hand",
    dx: 1,
    art: ["..w.", ".kk.", ".##.", ".##.", ".==.", ".##."],
  },
  {
    id: "boba",
    label: "珍奶",
    slot: "hand",
    c1: "#d9b38c",
    at: "hand",
    dx: 1,
    art: [".k...", "wwww.", "+##+.", "+##+.", "+==+.", "+kk+.", ".++.."],
  },
  {
    id: "mic",
    label: "麥克風",
    slot: "hand",
    c1: "#3a3a44",
    at: "hand",
    dx: 1,
    art: [".kk.", "kwwk", ".kk.", "..#.", "..#.", "..#."],
  },
  {
    id: "phone",
    label: "手機",
    slot: "hand",
    c1: "#2b2b33",
    at: "hand",
    dx: 1,
    art: ["####", "#bb#", "#bb#", "#bw#", "#bb#", "####"],
  },
  {
    id: "controller",
    label: "遊戲手把",
    slot: "hand",
    c1: "#7c3aed",
    at: "hand",
    dx: 0,
    art: [".######.", "#k#..wr#", "########", "##....##"],
  },
  // back
  {
    id: "backpack",
    label: "後背包",
    slot: "back",
    c1: "#e63946",
    at: "back",
    art: ["####", "####", "=###", "####", "####"],
  },
  {
    id: "wings",
    label: "翅膀",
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
