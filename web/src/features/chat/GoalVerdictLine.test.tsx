import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import type { ServerEvent } from "../../lib/api";
import type { BotItem } from "../../lib/chatTypes";
import type { GoalVerdict } from "../../lib/generated/api";
import { applyEvent, emptyChat } from "./chatState";
import { GoalVerdictLine, verdictPill } from "./GoalVerdictLine";

afterEach(cleanup);

const verdict = (v: Partial<GoalVerdict>): GoalVerdict => ({
  scope: "goal",
  passed: false,
  gaps: [],
  round: 1,
  needs_person: false,
  unclear: false,
  ...v,
});

let seq = 0;
const ev = (kind: string, body: unknown) =>
  ({
    seq: ++seq,
    at_ms: 0,
    kind,
    actor: "bot",
    body,
    client_id: null,
    thread_id: 1,
    turn_id: 1,
  }) as ServerEvent;

describe("the check of the goal under an answer", () => {
  it("says not passed and lists what is missing", () => {
    render(
      <GoalVerdictLine
        verdict={verdict({ gaps: ["沒有 IG 截圖", "FB 沒改"] })}
      />,
    );
    expect(screen.getByText("驗收沒過")).toBeTruthy();
    const list = screen.getByRole("list", { name: "沒過的地方" });
    expect(list.textContent).toContain("沒有 IG 截圖");
    expect(list.textContent).toContain("FB 沒改");
  });

  it("says passed, with the round when it took more than one, and no gaps", () => {
    render(<GoalVerdictLine verdict={verdict({ passed: true, round: 2 })} />);
    expect(screen.getByText("驗收通過（第 2 輪）")).toBeTruthy();
    expect(screen.queryByRole("list")).toBeNull();
    expect(verdictPill(verdict({ passed: true })).label).toBe("驗收通過");
  });

  it("asks the person, or says it gave no result", () => {
    expect(verdictPill(verdict({ needs_person: true })).status).toBe("wait");
    expect(verdictPill(verdict({ unclear: true })).status).toBe("untested");
  });

  it("shows nothing for a turn without a check", () => {
    const { container } = render(<GoalVerdictLine verdict={null} />);
    expect(container.innerHTML).toBe("");
  });

  it("follows the goal.verdict events of the turn, the latest one kept", () => {
    const s = [
      ev("turn.started", { model: "m" }),
      ev("goal.verdict", {
        scope: "goal",
        passed: false,
        gaps: ["沒有截圖"],
        round: 1,
      }),
      ev("goal.verdict", { scope: "goal", passed: true, gaps: [], round: 2 }),
    ].reduce(applyEvent, emptyChat);
    expect((s.items[0] as BotItem).verdict).toEqual(
      verdict({ passed: true, round: 2 }),
    );
  });
});
