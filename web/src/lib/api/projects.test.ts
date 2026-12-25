import { describe, expect, it } from "vitest";
import { isAddress } from "./projects";

describe("isAddress", () => {
  it("tells an address from a folder", () => {
    for (const a of [
      "https://github.com/me/app",
      " github.com/me/app",
      "git@github.com:me/app.git",
    ])
      expect(isAddress(a), a).toBe(true);
    for (const f of [
      "",
      "~/code",
      "/https://x",
      "C:\\code",
      "github.community",
    ])
      expect(isAddress(f), f).toBe(false);
  });
});
