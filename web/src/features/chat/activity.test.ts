import { describe, expect, it } from "vitest";
import type { StepLine } from "../../lib/chatTypes";
import { activityText, stepsDid, stepsSummary } from "./activity";

const step = (name: string, args: unknown, state = "running"): StepLine =>
  ({
    id: name,
    name,
    args,
    state,
    result: null,
    duration_ms: null,
    seq: 1,
  }) as StepLine;

describe("activity", () => {
  // FR-chat-13
  it("says_what_the_bot_is_doing", () => {
    expect(activityText(step("shell", { command: "du -sh /home/*" }))).toBe(
      "正在執行指令：du -sh /home/*",
    );
    expect(activityText(step("read_file", { path: "/a/b/app.txt" }))).toBe(
      "正在讀 app.txt",
    );
    expect(activityText(step("now", {}))).toBe("正在看現在的時間");
    // a tool nobody wrote words for keeps its name
    expect(activityText(step("zz", {}))).toBe("正在使用 zz");
  });

  it("says_what_the_step_waits_for_when_the_step_says_so", () => {
    const waits = step("browser", { action: "open" });
    waits.live = '@i18n:{"code":"browser_allow","params":{}}';
    expect(activityText(waits)).toContain("按「允許」");
    // ordinary output so far is not a status
    waits.live = "half done";
    expect(activityText(waits)).toBe("正在用瀏覽器");
  });

  it("cuts_a_long_command", () => {
    const text = activityText(step("shell", { command: "x".repeat(200) }));
    expect(text.length).toBeLessThan(60);
  });

  it("sums_up_folded_steps", () => {
    expect(stepsSummary([step("a", {}, "done"), step("b", {})])).toBe(
      "2 個步驟 · 1 個執行中",
    );
  });

  // the status line at the screen (FR scr 14, the drawer is #127)
  it("says_which_machine_s_screen_the_bot_is_at", () => {
    expect(
      activityText(step("computer", { action: "click", machine: "7" })),
    ).toBe("正在操作 7 的螢幕");
    expect(activityText(step("computer", { action: "screenshot" }))).toBe(
      "正在操作 host 的螢幕",
    );
  });

  it("names_what_an_answer_took_once_each_and_the_first_three_only", () => {
    const did = (...names: string[]) =>
      stepsDid(names.map((n) => step(n, {}, "done")));
    expect(did()).toBe("");
    expect(did("zz")).toBe("");
    const [web, now] = [did("web_search"), did("now")];
    expect(did("web_search", "now", "web_search", "zz")).toBe(`${web}、${now}`);
    expect(did("web_search", "now", "shell", "read_file")).toBe(
      `${web}、${now}、${did("shell")}等`,
    );
  });
});
