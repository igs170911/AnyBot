/** Colour palettes and the small bits of colour maths the editor needs. */

export const PALETTES: { id: string; label: string; colors: string[] }[] = [
  {
    id: "street",
    label: "街頭",
    colors: [
      "#1d1a17",
      "#f1efe9",
      "#e63946",
      "#ff7a00",
      "#6f7560",
      "#2a9d8f",
      "#3d5a40",
      "#b8692a",
    ],
  },
  {
    id: "neon",
    label: "霓虹",
    colors: [
      "#ff2fb9",
      "#00e5ff",
      "#fff200",
      "#5cff3a",
      "#9b5cf6",
      "#ff4d6d",
      "#2f6bff",
      "#ff9100",
    ],
  },
  {
    id: "pastel",
    label: "粉彩",
    colors: [
      "#ffc8dd",
      "#bde0fe",
      "#cdeac0",
      "#fde4a5",
      "#d9c8ff",
      "#ffd6a5",
      "#b8f2e6",
      "#f6e6f0",
    ],
  },
  {
    id: "earth",
    label: "大地",
    colors: [
      "#8b5e3c",
      "#c8a27a",
      "#a3b18a",
      "#588157",
      "#bc6c25",
      "#dda15e",
      "#6b705c",
      "#e9d8a6",
    ],
  },
  {
    id: "mono",
    label: "黑白",
    colors: [
      "#111111",
      "#2f2f2f",
      "#555555",
      "#7a7a7a",
      "#a0a0a0",
      "#c8c8c8",
      "#e6e6e6",
      "#ffffff",
    ],
  },
];

export const ALL_COLORS = PALETTES.flatMap((p) => p.colors);

const HEX6 = /^#[0-9a-f]{6}$/;

/** `#abc`, `abc`, `#aabbcc` or `AABBCC` as `#aabbcc`; `null` if it is not a colour. */
export function parseHex(text: string): string | null {
  let t = text.trim().toLowerCase();
  if (!t.startsWith("#")) t = `#${t}`;
  if (/^#[0-9a-f]{3}$/.test(t)) {
    t = `#${[...t.slice(1)].map((c) => c + c).join("")}`;
  }
  return HEX6.test(t) ? t : null;
}

export function toHsv(hex: string): [number, number, number] {
  const [r = 0, g = 0, b = 0] = [1, 3, 5].map(
    (i) => Number.parseInt(hex.slice(i, i + 2), 16) / 255,
  );
  const max = Math.max(r, g, b);
  const d = max - Math.min(r, g, b);
  let h = 0;
  if (d > 0) {
    if (max === r) h = ((g - b) / d + 6) % 6;
    else if (max === g) h = (b - r) / d + 2;
    else h = (r - g) / d + 4;
  }
  return [Math.round(h * 60), max === 0 ? 0 : d / max, max];
}

export function fromHsv(h: number, s: number, v: number): string {
  const f = (n: number) => {
    const k = (n + h / 60) % 6;
    return v - v * s * Math.max(0, Math.min(k, 4 - k, 1));
  };
  return `#${[f(5), f(3), f(1)]
    .map((x) =>
      Math.round(x * 255)
        .toString(16)
        .padStart(2, "0"),
    )
    .join("")}`;
}

/** The same colour with another hue, keeping saturation and brightness (grey stays grey, lifted a little). */
export function withHue(hex: string, hue: number): string {
  const [, s, v] = toHsv(hex);
  return fromHsv(hue, Math.max(s, 0.55), Math.max(v, 0.7));
}

const RECENT_KEY = "anybot.face.recent";

export function recentColors(): string[] {
  try {
    const raw = JSON.parse(localStorage.getItem(RECENT_KEY) ?? "[]");
    return Array.isArray(raw)
      ? raw.filter((c): c is string => typeof c === "string" && HEX6.test(c))
      : [];
  } catch {
    return [];
  }
}

/** Remember a colour the user settled on (newest first, at most eight). */
export function rememberColor(hex: string): string[] {
  const next = [hex, ...recentColors().filter((c) => c !== hex)].slice(0, 8);
  try {
    localStorage.setItem(RECENT_KEY, JSON.stringify(next));
  } catch {
    // storage may be blocked; the list just does not persist
  }
  return next;
}
