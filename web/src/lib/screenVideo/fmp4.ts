/** Wrapping an H.264 stream as fragmented MP4, one picture a fragment, for the browser's player (Media Source). */

/** How many ticks of the track's clock are one second. */
export const TICKS = 90_000;

type Part = Uint8Array | number[];

function join(parts: Part[]): Uint8Array<ArrayBuffer> {
  const out = new Uint8Array(parts.reduce((n, p) => n + p.length, 0));
  let at = 0;
  for (const p of parts) {
    out.set(p, at);
    at += p.length;
  }
  return out;
}

const u16 = (n: number) => [(n >> 8) & 255, n & 255];
const u32 = (n: number) => [
  (n >>> 24) & 255,
  (n >>> 16) & 255,
  (n >>> 8) & 255,
  n & 255,
];
const u64 = (n: number) => [...u32(Math.floor(n / 2 ** 32)), ...u32(n >>> 0)];
const zeros = (n: number) => new Array<number>(n).fill(0);
const ascii = (s: string) => [...s].map((c) => c.charCodeAt(0));

function box(name: string, ...parts: Part[]) {
  const body = join(parts);
  return join([u32(body.length + 8), ascii(name), body]);
}
/** A box that starts with its version and flags. */
const full = (name: string, flags: number, ...parts: Part[]) =>
  box(name, u32(flags), ...parts);

const MATRIX = [1, 0, 0, 0, 1, 0, 0, 0, 0x4000].flatMap((n, i) =>
  u32(i === 8 ? 0x40000000 : n * 0x10000),
);

function avc1(sps: Uint8Array, pps: Uint8Array, w: number, h: number) {
  const avcC = box(
    "avcC",
    [1, sps[1] ?? 0, sps[2] ?? 0, sps[3] ?? 0, 0xff, 0xe1],
    u16(sps.length),
    sps,
    [1],
    u16(pps.length),
    pps,
  );
  return box(
    "avc1",
    zeros(6),
    u16(1),
    zeros(16),
    u16(w),
    u16(h),
    u32(0x480000),
    u32(0x480000),
    zeros(4),
    u16(1),
    zeros(32),
    u16(0x18),
    [0xff, 0xff],
    avcC,
  );
}

/** What comes before the pictures: one video track of this size. No duration: it is live, so nothing is kept back. */
export function initSegment(
  sps: Uint8Array,
  pps: Uint8Array,
  { w, h }: { w: number; h: number },
) {
  const stbl = box(
    "stbl",
    full("stsd", 0, u32(1), avc1(sps, pps, w, h)),
    full("stts", 0, u32(0)),
    full("stsc", 0, u32(0)),
    full("stsz", 0, u32(0), u32(0)),
    full("stco", 0, u32(0)),
  );
  const minf = box(
    "minf",
    full("vmhd", 1, zeros(8)),
    box("dinf", full("dref", 0, u32(1), full("url ", 1))),
    stbl,
  );
  const mdia = box(
    "mdia",
    full("mdhd", 0, zeros(8), u32(TICKS), u32(0), u16(0x55c4), u16(0)),
    full("hdlr", 0, u32(0), ascii("vide"), zeros(12), [0]),
    minf,
  );
  const tkhd = full(
    "tkhd",
    3,
    zeros(8),
    u32(1),
    zeros(4),
    u32(0),
    zeros(16),
    MATRIX,
    u32(w * 0x10000),
    u32(h * 0x10000),
  );
  const mvhd = full(
    "mvhd",
    0,
    zeros(8),
    u32(TICKS),
    u32(0),
    u32(0x10000),
    u16(0x100),
    zeros(10),
    MATRIX,
    zeros(24),
    u32(2),
  );
  const trex = full("trex", 0, u32(1), u32(1), u32(0), u32(0), u32(0));
  return join([
    box("ftyp", ascii("iso5"), u32(0), ascii("iso5"), ascii("avc1")),
    box("moov", mvhd, box("trak", tkhd, mdia), box("mvex", trex)),
  ]);
}

export type Picture = {
  nals: Uint8Array[];
  key: boolean;
  /** When it is shown and for how long, in ticks. */
  at: number;
  lasts: number;
};

/** One picture as a fragment. */
export function fragment(seq: number, { nals, key, at, lasts }: Picture) {
  const data = join(nals.flatMap((n): Part[] => [u32(n.length), n]));
  // a picture to start from, or one that needs those before it
  const flags = key ? 0x02000000 : 0x01010000;
  const moof = (offset: number) =>
    box(
      "moof",
      full("mfhd", 0, u32(seq)),
      box(
        "traf",
        full("tfhd", 0x020000, u32(1)),
        full("tfdt", 0x01000000, u64(at)),
        full(
          "trun",
          0x000701,
          u32(1),
          u32(offset),
          u32(lasts),
          u32(data.length),
          u32(flags),
        ),
      ),
    );
  return join([moof(moof(0).length + 8), box("mdat", data)]);
}
