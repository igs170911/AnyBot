import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
} from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { t } from "../../i18n";
import type { StepLine } from "../../lib/chatTypes";
import { setMentionBots } from "../../lib/mentions";
import { AskedLine } from "./AskedLine";
import { Steps } from "./Steps";
import { stepsOnly } from "./turnParts";

afterEach(cleanup);

const line = (over: Partial<StepLine>): StepLine => ({
  id: "c1",
  name: "use_skill",
  args: { name: "xlsx" },
  state: "done",
  result: "做法",
  duration_ms: 5,
  seq: 1,
  ...over,
});

describe("Steps", () => {
  // FR-skill-13
  it("a_use_skill_step_reads_used_the_skill_and_links_to_its_page", () => {
    const detail = { kind: "skill" as const, skill_id: 7, skill: "xlsx" };
    render(<Steps parts={stepsOnly([line({ detail })])} />);
    const link = screen.getByRole("link", {
      name: t("skills.used", { name: "xlsx" }),
    });
    expect(link.getAttribute("href")).toBe("#/manage/skills/7");
  });

  // FR-ask-3
  it("an_ask_bot_step_reads_asked_at_bot_and_the_tag_opens_that_conversation", () => {
    act(() => setMentionBots([{ id: 5, name: "乙" }], []));
    const detail = { kind: "asked_bot" as const, bot_id: 5, thread_id: 41 };
    const args = { bot: "乙", question: "一加一？" };
    render(
      <Steps
        parts={stepsOnly([
          line({ name: "ask_bot", args, detail, state: "running" }),
        ])}
      />,
    );
    expect(screen.getByText(t("chat.steps.asked"))).toBeTruthy();
    fireEvent.click(screen.getByText("@乙"));
    expect(window.location.hash).toBe("#/chat/5/41");
    expect(screen.getByText("一加一？")).toBeTruthy();
    act(() => setMentionBots([], []));
  });

  it("a_helper_reads_as_sent_out_and_under_the_answer_by_what_it_was_sent_for", () => {
    act(() => setMentionBots([{ id: 5, name: "甲" }], []));
    const detail = {
      kind: "asked_bot" as const,
      bot_id: 5,
      thread_id: 41,
      helper: "look" as const,
    };
    const args = { bot: "自己", question: "找出誰呼叫 save\n回報行號" };
    const step = line({ name: "ask_bot", args, detail });
    render(<Steps parts={stepsOnly([step])} />);
    expect(screen.getByText(t("chat.steps.helper"))).toBeTruthy();
    expect(screen.getByText("@甲")).toBeTruthy();
    render(<AskedLine steps={[step]} />);
    fireEvent.click(screen.getByText("找出誰呼叫 save"));
    expect(window.location.hash).toBe("#/chat/5/41");
    act(() => setMentionBots([], []));
  });

  it("other_tools_keep_the_normal_line", () => {
    render(
      <Steps
        parts={stepsOnly([line({ name: "shell", args: { command: "ls" } })])}
      />,
    );
    expect(screen.queryByRole("link")).toBeNull();
    const what = screen.getByText(t("chat.steps.tool.shell"));
    // the name in the program is still there to find, on hover
    expect(what.closest("button")?.title.startsWith("shell")).toBe(true);
  });

  // the Bot's picture opens from the status line and the drawer, not from a step
  it("a_running_browser_step_has_no_live_view_button_of_its_own", () => {
    render(
      <Steps
        parts={stepsOnly([
          line({ name: "browser", args: { action: "open" }, state: "running" }),
        ])}
      />,
    );
    expect(
      screen.queryByRole("button", { name: t("threads.live.open") }),
    ).toBeNull();
  });
});
