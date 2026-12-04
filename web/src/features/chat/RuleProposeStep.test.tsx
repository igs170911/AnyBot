import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { t } from "../../i18n";
import { fakeApi, reply } from "../../lib/fakeApi.testutil";
import type { GateRule } from "../../lib/gateApi";
import { RuleProposeStep } from "./RuleProposeStep";

afterEach(cleanup);

const RULE: GateRule = {
  id: 9,
  bot_id: 1,
  category: "text",
  action: "emoji",
  target: "*",
  machine: "*",
  result: "allow",
  note: "",
  enabled: true,
  hits: 0,
  last_hit_ms: null,
  phase: "reply",
  how: "fix",
  replace: "",
  status: "candidate",
  version: 1,
  can_restore: false,
  cases: ["好的 😀"],
};

describe("a proposed rule in the chat", () => {
  // FR-rule-8
  it("asks_with_the_reason_and_the_example_and_yes_makes_it_active", async () => {
    const api = fakeApi({
      "GET /gate/rules/:id/one": RULE,
      "POST /gate/rules/:id/accept": { ...RULE, status: "active" },
    });
    render(<RuleProposeStep ruleId={9} why="他說不要 emoji" />);
    expect(await screen.findByText(/有 emoji/)).toBeTruthy();
    expect(screen.getByText(/他說不要 emoji/)).toBeTruthy();
    expect(screen.getByText(/好的 😀/)).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: t("gate.text.yes") }));
    expect(await screen.findByText(t("gate.text.accepted"))).toBeTruthy();
    expect(api.called("POST /gate/rules/:id/accept")).toHaveLength(1);
  });

  // FR-rule-16
  it("no_turns_it_down_for_good", async () => {
    const api = fakeApi({
      "GET /gate/rules/:id/one": RULE,
      "POST /gate/rules/:id/dismiss": { ...RULE, status: "dismissed" },
    });
    render(<RuleProposeStep ruleId={9} why="" />);
    fireEvent.click(
      await screen.findByRole("button", { name: t("gate.text.no") }),
    );
    expect(await screen.findByText(t("gate.text.declined"))).toBeTruthy();
    expect(api.called("POST /gate/rules/:id/dismiss")).toHaveLength(1);
  });

  // FR-rule-9
  it("a_rule_that_misses_its_case_says_so_and_stays_a_candidate", async () => {
    fakeApi({
      "GET /gate/rules/:id/one": RULE,
      "POST /gate/rules/:id/accept": () =>
        reply(400, { error: "gate:case_failed" }),
    });
    render(<RuleProposeStep ruleId={9} why="" />);
    fireEvent.click(
      await screen.findByRole("button", { name: t("gate.text.yes") }),
    );
    expect(await screen.findByText(t("gate.error.case_failed"))).toBeTruthy();
    expect(
      screen.getByRole("button", { name: t("gate.text.yes") }),
    ).toBeTruthy();
  });

  it("a_proposal_that_is_gone_says_so", async () => {
    fakeApi({ "GET /gate/rules/:id/one": () => reply(404, {}) });
    render(<RuleProposeStep ruleId={9} why="" />);
    expect(await screen.findByText(t("gate.text.gone"))).toBeTruthy();
  });
});
