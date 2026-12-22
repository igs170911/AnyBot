import { describe, expect, it } from "vitest";
import { fragment, initSegment, TICKS } from "./fmp4";

type Box = { name: string; body: Uint8Array };

/** The boxes in `data`: each says its length and name. Throws when a length does not add up. */
function boxes(data: Uint8Array): Box[] {
  const out: Box[] = [];
  let at = 0;
  while (at < data.length) {
    const len = new DataView(data.buffer, data.byteOffset + at).getUint32(0);
    if (len < 8 || at + len > data.length) throw new Error(`bad box at ${at}`);
    out.push({
      name: String.fromCharCode(...data.subarray(at + 4, at + 8)),
      body: data.subarray(at + 8, at + len),
    });
    at += len;
  }
  return out;
}

function find(data: Uint8Array, ...path: string[]): Uint8Array {
  let now = data;
  for (const name of path) {
    const b = boxes(now).find((x) => x.name === name);
    if (!b) throw new Error(`no ${name}`);
    now = b.body;
  }
  return now;
}

const view = (d: Uint8Array) => new DataView(d.buffer, d.byteOffset, d.length);
const sps = new Uint8Array([0x67, 0x42, 0xc0, 0x28, 9]);
const pps = new Uint8Array([0x68, 7]);

describe("fmp4", () => {
  it("describes_a_live_video_of_the_size_and_codec_it_is_told", () => {
    const init = initSegment(sps, pps, { w: 1600, h: 900 });
    expect(boxes(init).map((b) => b.name)).toEqual(["ftyp", "moov"]);
    // no duration: a player that knows it is live keeps nothing back
    expect(view(find(init, "moov", "mvhd")).getUint32(16)).toBe(0);
    const tkhd = view(find(init, "moov", "trak", "tkhd"));
    expect(tkhd.getUint32(tkhd.byteLength - 8)).toBe(1600 * 65536);
    expect(tkhd.getUint32(tkhd.byteLength - 4)).toBe(900 * 65536);
    expect(view(find(init, "moov", "trak", "mdia", "mdhd")).getUint32(12)).toBe(
      TICKS,
    );
    const stsd = find(init, "moov", "trak", "mdia", "minf", "stbl", "stsd");
    const avc1 = boxes(stsd.subarray(8))[0];
    expect(avc1.name).toBe("avc1");
    expect([
      view(avc1.body).getUint16(24),
      view(avc1.body).getUint16(26),
    ]).toEqual([1600, 900]);
    const avcC = find(avc1.body.subarray(78), "avcC");
    expect([...avcC]).toEqual([
      1,
      0x42,
      0xc0,
      0x28,
      0xff,
      0xe1,
      0,
      5,
      ...sps,
      1,
      0,
      2,
      ...pps,
    ]);
    expect(find(init, "moov", "mvex", "trex").length).toBe(24);
  });

  it("puts_one_picture_in_a_fragment_that_points_at_its_bytes", () => {
    const nals = [new Uint8Array([0x65, 1, 2]), new Uint8Array([0x65, 3])];
    const at = 2 ** 33 + 5;
    const f = fragment(7, { nals, key: true, at, lasts: 1500 });
    expect(view(find(f, "moof", "mfhd")).getUint32(4)).toBe(7);
    const tfdt = view(find(f, "moof", "traf", "tfdt"));
    expect(tfdt.getUint32(4) * 2 ** 32 + tfdt.getUint32(8)).toBe(at);
    const trun = view(find(f, "moof", "traf", "trun"));
    const [count, offset, lasts, size, flags] = [4, 8, 12, 16, 20].map((o) =>
      trun.getUint32(o),
    );
    expect([count, lasts, size, flags]).toEqual([1, 1500, 13, 0x02000000]);
    expect([...f.subarray(offset, offset + size)]).toEqual([
      0, 0, 0, 3, 0x65, 1, 2, 0, 0, 0, 2, 0x65, 3,
    ]);
    const next = fragment(8, { nals, key: false, at: 0, lasts: 1 });
    expect(view(find(next, "moof", "traf", "trun")).getUint32(20)).toBe(
      0x01010000,
    );
  });
});
