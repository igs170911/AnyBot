import fc from "fast-check";
import { describe, expect, it } from "vitest";
import { codecOf, isIdr, isPps, isSps, nalUnits, sizeOf } from "./h264";

/** Writes bits as a stream does: Exp-Golomb numbers, and the 03 that keeps start codes out. */
class Writer {
  private bits: number[] = [];
  u(n: number, v: number) {
    for (let i = n - 1; i >= 0; i--) this.bits.push(Math.floor(v / 2 ** i) % 2);
    return this;
  }
  ue(v: number) {
    const n = Math.floor(Math.log2(v + 1));
    return this.u(n, 0).u(n + 1, v + 1);
  }
  bytes(head: number): Uint8Array {
    const bits = [...this.bits, 1];
    while (bits.length % 8) bits.push(0);
    const out = [head];
    let zeros = 0;
    for (let i = 0; i < bits.length; i += 8) {
      const b = bits.slice(i, i + 8).reduce((v, x) => v * 2 + x, 0);
      if (zeros >= 2 && b <= 3) {
        out.push(3);
        zeros = 0;
      }
      out.push(b);
      zeros = b === 0 ? zeros + 1 : 0;
    }
    return new Uint8Array(out);
  }
}

/** A sequence parameter set for a picture of `w`×`h` (even numbers), as an encoder of `profile` writes it. */
function spsFor(profile: number, w: number, h: number, order: number) {
  const s = new Writer().u(8, profile).u(8, 0xc0).u(8, 40).ue(0);
  if (profile === 100) s.ue(1).ue(0).ue(0).u(1, 0).u(1, 0);
  s.ue(0).ue(order);
  if (order === 0) s.ue(2);
  s.ue(1).u(1, 0);
  const [mw, mh] = [Math.ceil(w / 16), Math.ceil(h / 16)];
  s.ue(mw - 1)
    .ue(mh - 1)
    .u(1, 1)
    .u(1, 1);
  const [cx, cy] = [(mw * 16 - w) / 2, (mh * 16 - h) / 2];
  if (cx || cy) s.u(1, 1).ue(0).ue(cx).ue(0).ue(cy);
  else s.u(1, 0);
  return s.u(1, 0).bytes(0x67);
}

describe("h264", () => {
  it("takes_an_access_unit_apart_whatever_start_codes_it_uses", () => {
    const nal = fc
      .uint8Array({ minLength: 1, maxLength: 40 })
      // a unit has no start code inside it and does not end with a zero
      .map((a) => a.map((b) => b || 1));
    fc.assert(
      fc.property(
        fc.array(fc.tuple(nal, fc.boolean()), { minLength: 1, maxLength: 6 }),
        (units) => {
          const unit = units.flatMap(([n, long]) => [
            ...(long ? [0, 0, 0, 1] : [0, 0, 1]),
            ...n,
          ]);
          expect(nalUnits(new Uint8Array(unit))).toEqual(
            units.map(([n]) => new Uint8Array(n)),
          );
        },
      ),
    );
    expect(nalUnits(new Uint8Array([1, 2, 3]))).toEqual([]);
  });

  it("reads_the_size_of_any_picture_from_its_parameter_set", () => {
    const even = (max: number) => fc.integer({ min: 8, max }).map((n) => n * 2);
    fc.assert(
      fc.property(
        fc.constantFrom(66, 77, 100),
        even(2048),
        even(2048),
        fc.constantFrom(0, 2),
        (profile, w, h, order) => {
          expect(sizeOf(spsFor(profile, w, h, order))).toEqual({ w, h });
        },
      ),
    );
  });

  it("tells_the_units_apart_and_names_the_codec", () => {
    const sps = spsFor(66, 1600, 900, 2);
    expect(codecOf(sps)).toBe("avc1.42c028");
    expect([isSps(sps), isPps(sps), isIdr(sps)]).toEqual([true, false, false]);
    expect(isPps(new Uint8Array([0x68]))).toBe(true);
    expect(isIdr(new Uint8Array([0x65]))).toBe(true);
    // nonsense is answered, not hung on
    expect(sizeOf(new Uint8Array([0x67])).w).toBeGreaterThan(0);
  });
});
