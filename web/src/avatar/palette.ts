export const WH = "#ffffff";
export const YEL = "#f2c14e";
export const GR = "#bdbdbd";
export const BL = "#7fc8ff";
export const PK = "#ff9fb2";
export const DK = "#2b2620";

function channels(c: string): [number, number, number] {
  return [1, 3, 5].map((i) => Number.parseInt(c.slice(i, i + 2), 16)) as [
    number,
    number,
    number,
  ];
}

function hex(rgb: number[]): string {
  return `#${rgb.map((v) => Math.trunc(v).toString(16).padStart(2, "0")).join("")}`;
}

export function shade(c: string, k = 0.78): string {
  return hex(channels(c).map((v) => v * k));
}

export function light(c: string, k = 0.35): string {
  return hex(channels(c).map((v) => v + (255 - v) * k));
}
