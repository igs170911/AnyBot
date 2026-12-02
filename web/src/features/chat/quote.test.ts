import { describe, expect, it } from "vitest";
import { asQuote } from "./quote";

describe("asQuote", () => {
  it("prefixes_every_line_and_leaves_room_to_type", () => {
    expect(asQuote("一\n\n二")).toBe("> 一\n>\n> 二\n\n");
  });
});
