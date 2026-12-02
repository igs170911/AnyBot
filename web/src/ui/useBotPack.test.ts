import { describe, expect, it } from "vitest";
import { fileNameOf } from "./useBotPack";

describe("fileNameOf", () => {
  it("bot_file_name_has_no_path_characters", () => {
    expect(fileNameOf("小研")).toBe("小研.anybot");
    expect(fileNameOf('a/b: c*"d')).toBe("a_b_c_d.anybot");
  });
});
