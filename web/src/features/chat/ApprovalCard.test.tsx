import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { t } from "../../i18n";
import type { ApprovalCardData } from "../../lib/chatTypes";
import { ApprovalCard } from "./ApprovalCard";

afterEach(cleanup);

const card = (over: Partial<ApprovalCardData> = {}): ApprovalCardData => ({
  kind: "approve",
  id: "a1",
  thread_id: 1,
  tool: "shell",
  machine: "this",
  mode: "ask",
  why: "no_rule",
  unreadable: null,
  rule: null,
  shown: "rm -rf build",
  actions: [
    {
      category: "shell",
      action: "run",
      target: "rm -rf build",
      outcome: "ask",
    },
  ],
  drafts: [
    {
      category: "shell",
      action: "run",
      target: "rm -rf build",
      machine: "this",
    },
  ],
  deadline_ms: Date.now() + 60_000,
  ...over,
});

const always = () =>
  screen.queryByRole("button", { name: t("gate.card.allowAlways") });

describe("ApprovalCard", () => {
  it("offers allow-always when saving a rule would help", () => {
    render(<ApprovalCard card={card()} turnId={1} botName="Bot" />);
    expect(always()).not.toBeNull();
  });

  it("hides allow-always when the gate says a rule could not help (#294)", () => {
    render(
      <ApprovalCard
        card={card({ allow_always: false })}
        turnId={1}
        botName="Bot"
      />,
    );
    expect(always()).toBeNull();
    expect(
      screen.getByRole("button", { name: t("gate.card.allowOnce") }),
    ).not.toBeNull();
  });
});
