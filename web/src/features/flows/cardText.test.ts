import { describe, expect, it } from "vitest";
import type { FlowNode } from "../../lib/api/flows";
import { cardText } from "./cardText";

const bots = [{ id: 1, name: "研究助理" }];
const n = (x: object) => ({ id: 2, x: 0, y: 0, ...x }) as FlowNode;

describe("card text", () => {
  it("shows each kind's title and line", () => {
    expect(cardText(n({ type: "trigger" }), bots).title).toBe("手動");
    expect(
      cardText(n({ type: "prompt", text: "今天的主題\n育兒、親子" }), bots),
    ).toEqual({
      title: "今天的主題",
      sub: "育兒、親子",
    });
    expect(cardText(n({ type: "prompt", text: "" }), bots).title).toBe(
      "還沒寫",
    );
    expect(
      cardText(n({ type: "material", files: ["a", "b"] }), bots).title,
    ).toBe("2 個檔案");
    expect(cardText(n({ type: "material", files: [] }), bots).title).toBe(
      "還沒選檔案",
    );
    expect(
      cardText(n({ type: "bot", bot: 1, task: "找 5 則", files: false }), bots),
    ).toMatchObject({
      title: "找 5 則",
      sub: "研究助理",
      bot: 1,
    });
    expect(
      cardText(n({ type: "bot", bot: 0, task: "", files: false }), bots).sub,
    ).toBe("選一個 Bot");
    expect(
      cardText(n({ type: "model", prompt: "摘要", model: "husky" }), bots).sub,
    ).toBe("husky");
    expect(
      cardText(n({ type: "model", prompt: "", model: "" }), bots).sub,
    ).toBe("選一個模型");
    expect(
      cardText(
        n({
          type: "check",
          condition: "每則都有連結？",
          judge: { by: "bot", bot: 1 },
        }),
        bots,
      ).sub,
    ).toBe("由 研究助理 判斷");
    expect(
      cardText(
        n({
          type: "check",
          condition: "x",
          judge: { by: "model", provider_id: 1, model: "m" },
        }),
        bots,
      ).sub,
    ).toBe("由 m 判斷");
    expect(
      cardText(n({ type: "approve", prompt: "要寄出嗎？" }), bots).title,
    ).toBe("要寄出嗎？");
    expect(
      cardText(
        n({
          type: "output",
          bot: 1,
          notify: true,
          save: false,
          text: "「{結果}」",
        }),
        bots,
      ),
    ).toMatchObject({
      title: "放進 研究助理 的聊天＋通知你",
      sub: "「{結果}」",
    });
    expect(
      cardText(
        n({ type: "output", bot: null, notify: false, save: true, text: "" }),
        bots,
      ).title,
    ).toBe("存成檔案");
    expect(
      cardText(
        n({ type: "output", bot: null, notify: false, save: false, text: "" }),
        bots,
      ).title,
    ).toBe("還沒選放哪裡");
  });

  it("a Bot that is gone shows in red", () => {
    expect(
      cardText(n({ type: "bot", bot: 9, task: "x", files: false }), bots).error,
    ).toBe("這個 Bot 已經不在了");
    expect(
      cardText(
        n({ type: "check", condition: "x", judge: { by: "bot", bot: 9 } }),
        bots,
      ).error,
    ).toBe("這個 Bot 已經不在了");
    expect(
      cardText(
        n({ type: "output", bot: 9, notify: false, save: false, text: "" }),
        bots,
      ).error,
    ).toBe("這個 Bot 已經不在了");
  });
});
