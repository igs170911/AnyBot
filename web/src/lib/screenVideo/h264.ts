/** Reading an H.264 stream just enough to wrap it for the browser's player. */

const SPS = 7;
const PPS = 8;
const IDR = 5;

/** The NAL units of one access unit (Annex B: each behind 00 00 01 or 00 00 00 01). */
export function nalUnits(unit: Uint8Array): Uint8Array[] {
  const out: Uint8Array[] = [];
  let start = -1;
  const end = unit.length;
  for (let i = 0; i + 2 < end; i++) {
    if (unit[i] !== 0 || unit[i + 1] !== 0 || unit[i + 2] !== 1) continue;
    if (start >= 0) push(out, unit, start, i);
    start = i + 3;
    i += 2;
  }
  if (start >= 0) push(out, unit, start, end);
  return out;
}

/** The zeros before the next start code are not part of a unit (a unit never ends with one). */
function push(out: Uint8Array[], unit: Uint8Array, from: number, to: number) {
  let end = to;
  while (end > from && unit[end - 1] === 0) end--;
  if (end > from) out.push(unit.subarray(from, end));
}

export const kindOf = (nal: Uint8Array) => (nal[0] ?? 0) & 0x1f;
export const isSps = (nal: Uint8Array) => kindOf(nal) === SPS;
export const isPps = (nal: Uint8Array) => kindOf(nal) === PPS;
export const isIdr = (nal: Uint8Array) => kindOf(nal) === IDR;

/** `avc1.PPCCLL`: the profile and level the stream says it is. */
export function codecOf(sps: Uint8Array): string {
  const hex = [sps[1], sps[2], sps[3]].map((b) =>
    (b ?? 0).toString(16).padStart(2, "0"),
  );
  return `avc1.${hex.join("")}`;
}

/** Reads bits, first the highest of each byte; past the end there are only zeros. */
class Bits {
  private at = 0;
  constructor(private readonly data: number[]) {}
  bit(): number {
    const byte = this.data[this.at >> 3] ?? 0;
    const bit = (byte >> (7 - (this.at & 7))) & 1;
    this.at++;
    return bit;
  }
  bits(n: number): number {
    let v = 0;
    for (let i = 0; i < n; i++) v = v * 2 + this.bit();
    return v;
  }
  /** An unsigned Exp-Golomb number. */
  ue(): number {
    let zeros = 0;
    while (zeros < 32 && this.bit() === 0) zeros++;
    return 2 ** zeros - 1 + this.bits(zeros);
  }
  se(): number {
    const v = this.ue();
    return v % 2 ? (v + 1) / 2 : -v / 2;
  }
}

/** Without the 03 that keeps start codes out of a unit. */
function unescaped(nal: Uint8Array): number[] {
  const out: number[] = [];
  let zeros = 0;
  for (const b of nal) {
    if (zeros >= 2 && b === 3) {
      zeros = 0;
      continue;
    }
    out.push(b);
    zeros = b === 0 ? zeros + 1 : 0;
  }
  return out;
}

/** The profiles that say more about their colours before the size. */
const HIGH = new Set([100, 110, 122, 244, 44, 83, 86, 118, 128, 138, 139, 134]);

function skipScaling(b: Bits, size: number) {
  let last = 8;
  let next = 8;
  for (let i = 0; i < size; i++) {
    if (next !== 0) next = (last + b.se() + 256) % 256;
    last = next === 0 ? last : next;
  }
}

function skipColours(b: Bits): number {
  const chroma = b.ue();
  if (chroma === 3) b.bit();
  b.ue();
  b.ue();
  b.bit();
  if (b.bit())
    for (let i = 0; i < (chroma === 3 ? 12 : 8); i++) {
      const scaled = b.bit();
      if (scaled) skipScaling(b, i < 6 ? 16 : 64);
    }
  return chroma;
}

/** The size of the picture a sequence parameter set describes. */
export function sizeOf(sps: Uint8Array): { w: number; h: number } {
  const b = new Bits(unescaped(sps.subarray(1)));
  const profile = b.bits(8);
  b.bits(16);
  b.ue();
  const chroma = HIGH.has(profile) ? skipColours(b) : 1;
  b.ue();
  const order = b.ue();
  if (order === 0) b.ue();
  else if (order === 1) {
    b.bit();
    b.se();
    b.se();
    const n = Math.min(b.ue(), 255);
    for (let i = 0; i < n; i++) b.se();
  }
  b.ue();
  b.bit();
  const w = (b.ue() + 1) * 16;
  const rows = b.ue() + 1;
  const frames = b.bit();
  if (!frames) b.bit();
  b.bit();
  const h = rows * 16 * (2 - frames);
  if (!b.bit()) return { w, h };
  const [left, right, top, bottom] = [b.ue(), b.ue(), b.ue(), b.ue()];
  const x = chroma === 1 || chroma === 2 ? 2 : 1;
  const y = (chroma === 1 ? 2 : 1) * (2 - frames);
  return { w: w - (left + right) * x, h: h - (top + bottom) * y };
}
