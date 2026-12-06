import { describe, expect, it } from "vitest";
import {
  humanSize,
  MAX_FILE_BYTES,
  pastedName,
  tooBig,
} from "./attachmentState";

describe("attachments", () => {
  it("too_big_shows_red_text", () => {
    expect(tooBig({ name: "a.bin", size: MAX_FILE_BYTES })).toBe("");
    expect(tooBig({ name: "大.bin", size: MAX_FILE_BYTES + 1 })).toBe(
      "「大.bin」超過 50 MB",
    );
  });
  it("sizes_read_naturally", () => {
    expect(humanSize(300)).toBe("300 B");
    expect(humanSize(2048)).toBe("2.0 KB");
    expect(humanSize(5 * 1024 * 1024)).toBe("5.0 MB");
  });
  it("pasted_picture_gets_a_name", () => {
    const f = new File(["x"], "image.png", { type: "image/png" });
    expect(pastedName(f, 0)).toBe("貼上的圖片.png");
    expect(pastedName(f, 1)).toBe("貼上的圖片-2.png");
    expect(
      pastedName(new File(["x"], "貓.jpg", { type: "image/jpeg" }), 0),
    ).toBe("貓.jpg");
  });
});
