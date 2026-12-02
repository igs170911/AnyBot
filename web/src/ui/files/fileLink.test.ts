import { describe, expect, it } from "vitest";
import { fileIdOf } from "./fileLink";

const ID = "ab".repeat(16);

describe("fileIdOf", () => {
  it("finds_the_id_in_the_forms_a_bot_may_write", () => {
    expect(fileIdOf(`/api/files/${ID}`)).toBe(ID);
    expect(fileIdOf(`/api/files/${ID}/content`)).toBe(ID);
    expect(fileIdOf(`files/${ID}`)).toBe(ID);
    expect(
      fileIdOf(`http://192.168.1.5:7700/api/files/${ID}/content?view=1`),
    ).toBe(ID);
  });

  it("ignores_other_links", () => {
    expect(fileIdOf("https://example.com/files/abc")).toBeNull();
    expect(fileIdOf(`/api/files/${ID}/other`)).toBeNull();
    expect(fileIdOf(undefined)).toBeNull();
  });
});
