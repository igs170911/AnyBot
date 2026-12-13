import { describe, expect, it } from "vitest";
import type { BotItem } from "../../lib/chatTypes";
import {
  argLine,
  limitTitle,
  methodLetter,
  resumeLine,
  runningTool,
  stateLabel,
  stateStatus,
  stepsLabel,
  waitingCard,
  waitingForYou,
} from "./stepState";

const bot = (over: Partial<BotItem>): BotItem => ({
  kind: "bot",
  turn_id: 1,
  seq: 1,
  end_seq: 1,
  at_ms: 0,
  text: "",
  status: "running",
  interrupted: false,
  model: null,
  duration_ms: null,
  input: null,
  output: null,
  error: null,
  notes: [],
  steps: [],
  resume: [],
  speaker: null,
  nth: null,
  total: null,
  versions: [],
  reactions: [],
  ...over,
});

describe("steps", () => {
  // FR-chat-12
  it("names every state in the old words", () => {
    expect(
      (
        [
          "waiting",
          "running",
          "done",
          "failed",
          "denied",
          "stopped",
          "unknown",
        ] as const
      ).map(stateLabel),
    ).toEqual([
      "等你允許",
      "執行中",
      "完成",
      "失敗",
      "被拒絕",
      "已停止",
      "結果不明",
    ]);
    expect(stateStatus("waiting")).toBe("wait");
    expect(stateStatus("denied")).toBe("error");
    expect(stateStatus("done")).toBe("ok");
  });

  it("writes arguments in one short line", () => {
    expect(argLine({ path: "~/a.txt", n: 2 })).toBe("path: ~/a.txt，n: 2");
    expect(argLine({})).toBe("");
    expect(argLine({ text: "x".repeat(200) }).length).toBe(73);
    expect(argLine(null)).toBe("");
  });

  it("labels the toggle with the number of steps", () => {
    expect(stepsLabel(3, false)).toBe("顯示步驟（3）");
    expect(stepsLabel(3, true)).toBe("收起步驟");
  });

  it("finds the tool running now only in a running turn", () => {
    const step = (state: "running" | "done") => ({
      id: "a",
      name: "shell",
      args: {},
      state,
      result: null,
      duration_ms: null,
      seq: 1,
    });
    expect(runningTool([bot({ steps: [step("running")] })])).toBe("shell");
    expect(runningTool([bot({ steps: [step("done")] })])).toBeNull();
    expect(
      runningTool([bot({ status: "done", steps: [step("running")] })]),
    ).toBeNull();
  });

  it("knows when the turn waits for a decision", () => {
    const card = { kind: "limit", steps: 2, limit: 2 } as const;
    expect(waitingForYou([bot({ card })])).toBe(true);
    expect(waitingForYou([bot({ card: null })])).toBe(false);
    expect(waitingForYou([bot({ status: "done", card })])).toBe(false);
    expect(waitingCard([bot({ card })])).toBe("decide");
    const ask = {
      kind: "ask" as const,
      id: "q1",
      question: "部署到哪裡？",
      choices: [],
      deadline_ms: 1,
    };
    expect(waitingCard([bot({ card: ask })])).toBe("ask");
    expect(waitingCard([bot({ card: null })])).toBeNull();
  });

  // 12-11 水哥: the card is drawn only under the last message; with the person's own
  // message below it nothing can be answered, so the face must not say 等你回答
  it("does not wait at a card that has a message of the person below it", () => {
    const ask = {
      kind: "ask" as const,
      id: "q1",
      question: "？",
      choices: [],
      deadline_ms: 1,
    };
    const user = {
      kind: "user" as const,
      seq: 9,
      at_ms: 0,
      text: "我就是要你寄信過去再回信",
      attachments: [],
      memory: [],
      asked_by: null,
    };
    expect(waitingCard([bot({ card: ask }), user])).toBeNull();
    expect(waitingForYou([bot({ card: ask }), user])).toBe(false);
  });

  it("words the cards", () => {
    expect(limitTitle(8000)).toBe("已經做了 8,000 步，要繼續嗎？");
    expect(methodLetter(0)).toBe("A");
    expect(methodLetter(2)).toBe("C");
    expect(resumeLine({ name: "shell", state: "maybe" })).toBe(
      "這一步可能已經執行過：shell",
    );
    expect(resumeLine({ name: "shell", state: "not_run" })).toContain("還沒");
  });
});
