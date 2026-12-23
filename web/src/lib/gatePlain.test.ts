import { describe, expect, it } from "vitest";
import type { ApprovalCardData } from "./chatTypes";
import { otherActions, plainDoing } from "./gatePlain";

type Action = ApprovalCardData["actions"][number];
const act = (
  category: string,
  action: string,
  target: string,
  more: Partial<Action> = {},
): Action => ({ category, action, target, outcome: "ask", ...more });
const card = (
  tool: string,
  shown: string,
  actions: Action[],
): ApprovalCardData => ({
  kind: "approve",
  id: "a",
  thread_id: 1,
  tool,
  machine: "host",
  mode: "ask_all",
  why: "ask_all",
  unreadable: null,
  rule: null,
  shown,
  actions,
  drafts: [],
  deadline_ms: 0,
});

describe("plainDoing", () => {
  it("a command is one sentence and the command itself, once", () => {
    const c = card("shell", "rm -rf build", [
      act("command", "run", "rm -rf build"),
      act("file", "delete", "/w/build"),
    ]);
    expect(plainDoing(c, "小幫手")).toEqual({
      title: "小幫手 想執行這個指令",
      ask: "要執行這個指令，可以嗎？",
      object: "rm -rf build",
      raw: null,
    });
    expect(otherActions(c).map((a) => a.category)).toEqual(["file"]);
  });

  it("several commands on one line lists the ones to be asked", () => {
    const c = card("shell", "git add . && git push", [
      act("command", "run", "git add .", { outcome: "allow" }),
      act("command", "run", "git push"),
    ]);
    expect(otherActions(c).map((a) => a.target)).toEqual(["git push"]);
  });

  it("a file shows its path, and the whole call stays one click away", () => {
    const shown = 'edit {"path":"a.md","new":"x"}';
    const c = card("edit", shown, [act("file", "write", "/w/a.md")]);
    expect(plainDoing(c, "B")).toEqual({
      title: "B 想改這個檔案",
      ask: "要改這個檔案，可以嗎？",
      object: "/w/a.md",
      raw: shown,
    });
  });

  it("a path that is just the end of the full one is not offered as more", () => {
    const c = card("read", "a.md", [act("file", "read", "/w/a.md")]);
    expect(plainDoing(c, "B").raw).toBeNull();
  });

  it("sending a file is said as sending, not as reading", () => {
    const c = card("send_file", 'send_file {"path":"a.md"}', [
      act("file", "read", "/w/a.md"),
    ]);
    expect(plainDoing(c, "B").title).toBe("B 想把這個檔案傳給你");
  });

  it("a button on a page is named, and text from the page cannot run on", () => {
    const press = (text: string) =>
      plainDoing(
        card("browser", "https://shop.tw", [
          act("browser", "click", "shop.tw", { text }),
        ]),
        "B",
      ).title;
    expect(press("付款")).toBe("B 想按下網頁上的「付款」");
    expect(press("好".repeat(200)).length).toBeLessThan(60);
  });

  it("a tool with no arguments is just the sentence", () => {
    expect(
      plainDoing(card("now", "now", [act("tool", "run", "now")]), "B"),
    ).toEqual({
      title: "B 想看現在的時間",
      ask: "要看現在的時間，可以嗎？",
      object: null,
      raw: null,
    });
  });

  it("a tool's arguments read as lines", () => {
    const d = plainDoing(
      card("web_search", 'web_search {"query":"台北 天氣","n":3}', [
        act("tool", "run", "web_search"),
      ]),
      "B",
    );
    expect(d.title).toBe("B 想上網搜尋");
    expect(d.object).toBe("query: 台北 天氣\nn: 3");
  });

  it("a cut-off call is shown as it came, and an unknown tool by its name", () => {
    const d = plainDoing(
      card("lab", 'lab {"a":"b…', [act("tool", "run", "lab")]),
      "B",
    );
    expect(d.title).toBe("B 想使用「lab」這個工具");
    expect(d.object).toBe('lab {"a":"b…');
  });

  it("the action that has to be asked is the one the sentence is about", () => {
    const c = card("browser", "https://a.tw", [
      act("browser", "open", "a.tw", { outcome: "allow" }),
      act("browser", "submit", "a.tw", { text: "送出訂單" }),
    ]);
    expect(plainDoing(c, "B").title).toBe("B 想送出網頁上的「送出訂單」");
  });

  it("a kind the page does not know still gets a sentence", () => {
    const c = card("x", "x", [act("robot", "dance", "arm")]);
    expect(plainDoing(c, "B").title).toBe("B 想動到「robot」");
    expect(plainDoing(card("x", "x", []), "B").title).toBe(
      "B 想使用「x」這個工具",
    );
  });
});
