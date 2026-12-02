import { describe, expect, it } from "vitest";
import { asQuote, splitQuote } from "./quote";

describe("asQuote", () => {
  it("prefixes_every_line_and_leaves_room_to_type", () => {
    expect(asQuote("一\n\n二")).toBe("> 一\n>\n> 二\n\n");
  });
});

describe("splitQuote", () => {
  it("takes_the_leading_quote_off_what_was_typed", () => {
    expect(splitQuote(`${asQuote("一\n\n二")}好的`)).toEqual({
      quote: "一\n\n二",
      rest: "好的",
    });
  });

  it("leaves_plain_text_alone", () => {
    expect(splitQuote("沒有引用 > 這不是")).toEqual({
      quote: null,
      rest: "沒有引用 > 這不是",
    });
  });
});
