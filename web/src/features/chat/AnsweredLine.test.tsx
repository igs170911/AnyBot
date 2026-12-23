import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { t } from "../../i18n";
import type { StepLine } from "../../lib/chatTypes";
import { AnsweredLine } from "./AnsweredLine";

afterEach(cleanup);
const step = (name: string, result: string | null): StepLine =>
  ({
    id: `${name}${result}`,
    name,
    state: "done",
    args: { question: "要寄給誰？" },
    result,
    at: 0,
  }) as unknown as StepLine;

describe("AnsweredLine", () => {
  it("keeps_the_question_and_the_answer_in_sight", () => {
    render(
      <AnsweredLine steps={[step("ask_user", "使用者回答：王經理：急")]} />,
    );
    const line = screen.getByRole("list", {
      name: t("chat.steps.answeredLabel"),
    });
    expect(line.textContent).toContain("要寄給誰？");
    expect(line.textContent).toContain(
      t("chat.steps.answered", { text: "王經理：急" }),
    );
  });

  it("says_nothing_without_an_answer", () => {
    const { container } = render(
      <AnsweredLine
        steps={[
          step("ask_user", null),
          step("ask_user", "使用者按了停止，問題沒有回答。"),
          step("shell", "使用者回答：x"),
        ]}
      />,
    );
    expect(container.textContent).toBe("");
  });
});
