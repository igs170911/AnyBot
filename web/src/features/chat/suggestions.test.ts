import { describe, expect, it } from "vitest";
import type { BotTemplate } from "../../lib/api";
import { fillIn } from "../../lib/fillIn";
import { introLine, pickSuggestions, templateOf } from "./suggestions";

const DEFAULT_SUGGESTIONS = pickSuggestions(null);
const face = { shape: "cat", accessory: null, color: "#fff" };
const templates: BotTemplate[] = [
  { id: "blank", label: "空白", description: "自己寫指示", face },
  { id: "dev", label: "開發助手", description: "讀程式、寫程式、除錯", face },
];

describe("suggestions", () => {
  it("finds the template by the Bot's description", () => {
    expect(templateOf({ description: "讀程式、寫程式、除錯" }, templates)).toBe(
      "dev",
    );
  });

  it("treats blank and unknown descriptions as no template", () => {
    expect(templateOf({ description: "自己寫指示" }, templates)).toBeNull();
    expect(templateOf({ description: "我改過了" }, templates)).toBeNull();
  });

  it("gives three chips from the template, or three generic ones", () => {
    expect(pickSuggestions("dev")).toHaveLength(3);
    expect(pickSuggestions("dev")).not.toEqual(DEFAULT_SUGGESTIONS);
    expect(pickSuggestions(null)).toEqual(DEFAULT_SUGGESTIONS);
    expect(pickSuggestions("nope")).toEqual(DEFAULT_SUGGESTIONS);
    expect(DEFAULT_SUGGESTIONS).toHaveLength(3);
  });

  it("asks for nothing it would need more words for", () => {
    // sent as they are, 「這段文字」 and 「這個主題」 would point at nothing
    for (const id of ["research", "writing", "support", "dev"])
      for (const x of pickSuggestions(id))
        expect(fillIn(x).select, x).not.toBeNull();
    for (const x of pickSuggestions("computer"))
      expect(fillIn(x).select, x).toBeNull();
  });

  it("uses the description in the intro, or a default line", () => {
    expect(introLine({ description: "查資料" })).toBe("查資料。試試看：");
    expect(introLine({ description: " " })).toContain("試試看");
    expect(introLine({ description: "自己寫指示" }, templates)).toBe(
      "有什麼想聊的都可以。試試看：",
    );
  });
});
