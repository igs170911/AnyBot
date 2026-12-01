import { describe, expect, it } from "vitest";
import type { FaceData } from "./BotFace";
import { FACE_COLORS, randomFace, sameFace } from "./faces";
import { ACCESSORIES, SHAPES } from "./pix";

describe("randomFace", () => {
  it("random_face_is_valid_and_different", () => {
    let face: FaceData = { shape: "cat", accessory: null, color: "#f2c14e" };
    for (let i = 0; i < 50; i++) {
      const next = randomFace(face);
      expect(sameFace(next, face)).toBe(false);
      expect(SHAPES.some((s) => s === next.shape)).toBe(true);
      expect(
        next.accessory === null ||
          ACCESSORIES.some((a) => a === next.accessory),
      ).toBe(true);
      expect(FACE_COLORS).toContain(next.color);
      face = next;
    }
  });
});
