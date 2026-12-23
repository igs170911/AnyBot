import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { t } from "../../i18n";
import type { ApprovalCardData, LoopCard } from "../../lib/chatTypes";
import { fakeApi, reply } from "../../lib/fakeApi.testutil";
import { WaitingRow } from "./WaitingRow";

afterEach(cleanup);

const ABOUT = {
  lead: null,
  botName: "小幫手",
  topic: "清快取",
  since: "剛剛",
  href: "#/chat/1/7",
};

const ask = (choices: string[]) =>
  ({
    kind: "ask",
    id: "q1",
    question: "部署到哪裡？",
    choices,
    deadline_ms: Date.now() + 60_000,
  }) as const;

const approval = (over: Partial<ApprovalCardData> = {}): ApprovalCardData => ({
  kind: "approve",
  id: "a1",
  thread_id: 7,
  tool: "shell",
  machine: "host",
  mode: "ask",
  why: "no_rule",
  unreadable: null,
  rule: null,
  shown: "rm -rf build && du -sh .",
  actions: [
    {
      category: "command",
      action: "run",
      target: "rm -rf build",
      outcome: "ask",
    },
    { category: "file", action: "delete", target: "/w/build", outcome: "ask" },
  ],
  drafts: [
    {
      category: "command",
      action: "run",
      target: "rm -rf build",
      machine: "host",
    },
  ],
  deadline_ms: Date.now() + 60_000,
  ...over,
});

function row(card: LoopCard, onDecide = vi.fn()) {
  render(
    <WaitingRow card={card} turnId={3} about={ABOUT} onDecide={onDecide} />,
  );
  return onDecide;
}
const button = (name: string) => screen.getByRole("button", { name });

describe("a question", () => {
  it("is its own title, with every choice a button and the conversation one click away", () => {
    const onDecide = row(ask(["正式機", "測試機"]));
    const it = screen.getByRole("region", { name: "小幫手 問你" });
    expect(within(it).getByText("部署到哪裡？").closest("a")?.hash).toBe(
      "#/chat/1/7",
    );
    expect(within(it).getByText("小幫手 · 清快取 · 剛剛")).toBeTruthy();
    expect(
      within(it)
        .getByRole("link", { name: t("now.open") })
        .getAttribute("href"),
    ).toBe("#/chat/1/7");
    fireEvent.click(button("測試機"));
    expect(onDecide).toHaveBeenCalledWith({
      decision: "answer",
      text: "測試機",
    });
  });

  // several can wait on one page: a digit must not answer them all
  it("no key answers it", () => {
    const onDecide = row(ask(["正式機", "測試機"]));
    fireEvent.keyDown(window, { key: "1" });
    expect(onDecide).not.toHaveBeenCalled();
  });

  it("takes an answer in the user's own words, not an empty one", () => {
    const onDecide = vi.fn();
    render(
      <WaitingRow
        card={ask([])}
        turnId={1}
        about={ABOUT}
        onDecide={onDecide}
      />,
    );
    const send = screen.getByRole("button", { name: t("chat.loop.send") });
    expect((send as HTMLButtonElement).disabled).toBe(true);
    const box = screen.getByRole("textbox", { name: t("chat.loop.askOwn") });
    fireEvent.change(box, { target: { value: "先備份再說" } });
    fireEvent.click(send);
    expect(onDecide).toHaveBeenCalledWith({
      decision: "answer",
      text: "先備份再說",
    });
  });

  it("Enter sends the own answer, Shift+Enter only breaks the line", () => {
    const onDecide = vi.fn();
    render(
      <WaitingRow
        card={ask([])}
        turnId={1}
        about={ABOUT}
        onDecide={onDecide}
      />,
    );
    const box = screen.getByRole("textbox", { name: t("chat.loop.askOwn") });
    fireEvent.keyDown(box, { key: "Enter" });
    expect(onDecide).not.toHaveBeenCalled();
    fireEvent.change(box, { target: { value: "好" } });
    fireEvent.keyDown(box, { key: "Enter", shiftKey: true });
    expect(onDecide).not.toHaveBeenCalled();
    fireEvent.keyDown(box, { key: "Enter" });
    expect(onDecide).toHaveBeenCalledWith({ decision: "answer", text: "好" });
  });
});

describe("an approval", () => {
  // FR-gate-12
  it("shows the whole command and every file it touches before the buttons, the rest under 詳細", async () => {
    const api = fakeApi({ "POST /gate/answer": { ok: true } });
    row(approval());
    expect(screen.getByText("要執行這個指令，可以嗎？")).toBeTruthy();
    expect(screen.getByText("rm -rf build && du -sh .")).toBeTruthy();
    expect(screen.getByText("/w/build")).toBeTruthy();
    expect(screen.queryByText(t("gate.why.no_rule"))).toBeNull();
    fireEvent.click(button(t("gate.card.details")));
    expect(screen.getByText(t("gate.why.no_rule"))).toBeTruthy();
    expect(button(t("gate.card.allowAlways"))).toBeTruthy();
    fireEvent.click(button(t("gate.card.deny")));
    await waitFor(() =>
      expect(api.called("POST /gate/answer")).toHaveLength(1),
    );
    expect(api.called("POST /gate/answer")[0].body).toMatchObject({
      thread_id: 7,
      turn_id: 3,
      choice: "deny_once",
    });
  });

  it("names the machine when it is another one", () => {
    row(approval({ machine: "*" }));
    expect(
      screen.getByText(`小幫手 · 清快取 · ${t("gate.machine.all")} · 剛剛`),
    ).toBeTruthy();
  });

  // FR-sec-15
  it("a doubtful site is in sight at once, and cannot be allowed for good", () => {
    row(approval({ warning: "phishing" }));
    expect(screen.getByRole("alert").textContent).toBe(t("gate.card.phishing"));
    fireEvent.click(button(t("gate.card.details")));
    expect(
      screen.queryByRole("button", { name: t("gate.card.allowAlways") }),
    ).toBeNull();
  });

  // FR-gate-13
  it("Enter presses nothing", () => {
    row(approval());
    expect(
      fireEvent.keyDown(button(t("gate.card.allowOnce")), { key: "Enter" }),
    ).toBe(false);
  });

  it("an 「always」 shows the rule it would save, and only that", async () => {
    const api = fakeApi({ "POST /gate/answer": reply(500, {}) });
    row(approval());
    fireEvent.click(button(t("gate.card.details")));
    fireEvent.click(button(t("gate.card.allowAlways")));
    expect(
      screen.queryByRole("button", { name: t("gate.card.allowOnce") }),
    ).toBeNull();
    fireEvent.click(button(t("gate.card.saveAllow")));
    await waitFor(() =>
      expect(document.querySelector(".gate-error")).toBeTruthy(),
    );
    expect(api.called("POST /gate/answer")[0].body).toMatchObject({
      choice: "allow_always",
    });
    // back to the two answers, which still work
    fireEvent.click(button(t("gate.card.back")));
    expect(
      (button(t("gate.card.allowOnce")) as HTMLButtonElement).disabled,
    ).toBe(false);
  });
});

it("the step limit goes on or stops, and a stuck one keeps everything it says", () => {
  const onDecide = row({ kind: "limit", steps: 800 } as LoopCard);
  fireEvent.click(button(t("chat.loop.resume")));
  fireEvent.click(button(t("chat.loop.stop")));
  expect(onDecide.mock.calls.map(([d]) => d.decision)).toEqual([
    "continue",
    "stop",
  ]);
  cleanup();
  row({
    kind: "stuck",
    reason: "r",
    summary: "lost",
    tried: "all",
    why: "",
    need: "",
    methods: ["go around"],
  } as unknown as LoopCard);
  expect(screen.getByText("清快取")).toBeTruthy();
  expect(screen.getByText("go around")).toBeTruthy();
  expect(button(t("chat.loop.teach"))).toBeTruthy();
});
