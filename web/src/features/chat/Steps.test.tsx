import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
} from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { t } from "../../i18n";
import type { StepLine } from "../../lib/chatTypes";
import { setMentionBots } from "../../lib/mentions";
import { Steps } from "./Steps";

const opened = vi.fn();
vi.mock("../../lib/browserLiveStore", () => ({
  openBrowserLive: () => opened(),
}));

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
    render(<Steps steps={[line({ detail })]} />);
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
        steps={[line({ name: "ask_bot", args, detail, state: "running" })]}
      />,
    );
    expect(screen.getByText(t("chat.steps.asked"))).toBeTruthy();
    fireEvent.click(screen.getByText("@乙"));
    expect(window.location.hash).toBe("#/chat/5/41");
    expect(screen.getByText("一加一？")).toBeTruthy();
    act(() => setMentionBots([], []));
  });

  it("other_tools_keep_the_normal_line", () => {
    render(
      <Steps steps={[line({ name: "shell", args: { command: "ls" } })]} />,
    );
    expect(screen.queryByRole("link")).toBeNull();
    expect(screen.getByText("shell")).toBeTruthy();
  });

  // FR-br-13
  it("a_running_browser_step_offers_the_live_view", () => {
    render(
      <Steps
        steps={[
          line({ name: "browser", args: { action: "open" }, state: "running" }),
        ]}
      />,
    );
    fireEvent.click(
      screen.getByRole("button", { name: t("threads.live.open") }),
    );
    expect(opened).toHaveBeenCalled();
  });

  it("a_finished_browser_step_does_not", () => {
    render(
      <Steps steps={[line({ name: "browser", args: { action: "open" } })]} />,
    );
    expect(
      screen.queryByRole("button", { name: t("threads.live.open") }),
    ).toBeNull();
  });
});
