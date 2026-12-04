import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { t } from "../../../i18n";
import { fakeApi } from "../../../lib/fakeApi.testutil";
import type { GateRule } from "../../../lib/gateApi";
import { momentText } from "../../../lib/gateText";
import { pick } from "../../../ui/select.testutil";
import { resetToasts } from "../../../ui/toastStore";
import { RulesPanel } from "./RulesPanel";

afterEach(() => {
  cleanup();
  resetToasts();
});

const base: GateRule = {
  id: 1,
  bot_id: 1,
  category: "command",
  action: "run",
  target: "git push*",
  machine: "*",
  result: "block",
  note: "",
  enabled: true,
  hits: 0,
  last_hit_ms: null,
  phase: "before",
  how: "",
  replace: "",
  status: "active",
  version: 1,
  can_restore: false,
  cases: [],
};
const TRAD: GateRule = {
  ...base,
  id: 2,
  category: "text",
  action: "simplified",
  target: "*",
  result: "allow",
  note: "@traditional",
  phase: "reply",
  how: "fix",
  hits: 3,
  last_hit_ms: 1_700_000_000_000,
  version: 2,
  can_restore: true,
};
const CAND: GateRule = {
  ...base,
  id: 3,
  category: "text",
  action: "contains",
  target: "foo",
  result: "allow",
  phase: "reply",
  how: "flag",
  status: "candidate",
  cases: ["a foo", "b foo"],
};
const list = { rules: [base, TRAD, CAND] };

describe("rules about text on the rules page", () => {
  // FR-rule-10
  it("shows_the_moment_hits_version_and_filters_by_moment_and_candidate", async () => {
    fakeApi({ "GET /gate/rules": list });
    render(<RulesPanel bot={1} />);
    expect(await screen.findByText("git push*")).toBeTruthy();
    const meta = screen.getByText(/@traditional|軟體|繁體/, { exact: false });
    expect(meta).toBeTruthy();
    const row = document.querySelector('[data-rule="2"]') as HTMLElement;
    expect(row.textContent).toContain(momentText("reply"));
    expect(row.textContent).toContain(t("gate.text.version", { n: 2 }));
    // the filter: only the moment before it acts
    const filter = () => document.querySelector(".gate-filter") as HTMLElement;
    pick(t("gate.text.moment_label"), momentText("before"), filter());
    expect(document.querySelector('[data-rule="2"]')).toBeNull();
    expect(document.querySelector('[data-rule="1"]')).not.toBeNull();
    pick(t("gate.text.moment_label"), t("gate.text.filterCandidate"), filter());
    expect(document.querySelector('[data-rule="3"]')).not.toBeNull();
    expect(document.querySelector('[data-rule="1"]')).toBeNull();
    expect(
      (document.querySelector('[data-rule="3"]') as HTMLElement).textContent,
    ).toContain(t("gate.text.candidateNote", { n: 2 }));
  });

  // FR-rule-10
  it("restore_goes_back_one_version_and_a_candidate_can_be_accepted_or_turned_down", async () => {
    const api = fakeApi({
      "GET /gate/rules": list,
      "POST /gate/rules/:id/restore": TRAD,
      "POST /gate/rules/:id/accept": { ...CAND, status: "active" },
      "POST /gate/rules/:id/dismiss": { ...CAND, status: "dismissed" },
    });
    render(<RulesPanel bot={1} />);
    await screen.findByText("git push*");
    const more = (id: number) =>
      fireEvent.click(
        within(
          document.querySelector(`[data-rule="${id}"]`) as HTMLElement,
        ).getByRole("button", { name: t("common.more") }),
      );
    more(2);
    fireEvent.click(
      screen.getByRole("menuitem", {
        name: new RegExp(t("gate.text.restore")),
      }),
    );
    await waitFor(() =>
      expect(api.called("POST /gate/rules/:id/restore")).toHaveLength(1),
    );
    more(3);
    fireEvent.click(
      screen.getByRole("menuitem", {
        name: new RegExp(`^${t("gate.text.yes")}`),
      }),
    );
    await waitFor(() =>
      expect(api.called("POST /gate/rules/:id/accept")).toHaveLength(1),
    );
    more(3);
    fireEvent.click(
      screen.getByRole("menuitem", {
        name: new RegExp(`^${t("gate.text.no")}`),
      }),
    );
    await waitFor(() =>
      expect(api.called("POST /gate/rules/:id/dismiss")).toHaveLength(1),
    );
  });

  // FR-rule-1, FR-rule-9
  it("adding_a_rule_about_text_posts_its_moment_condition_how_and_cases", async () => {
    const api = fakeApi({
      "GET /gate/rules": { rules: [] },
      "POST /gate/rules": CAND,
    });
    render(<RulesPanel bot={3} />);
    fireEvent.click(
      await screen.findByRole("button", { name: t("gate.rules.add") }),
    );
    const box = screen.getByRole("dialog");
    pick(t("gate.text.moment_label"), momentText("reply"), box);
    pick(t("gate.text.cond_label"), t("gate.text.cond.contains"), box);
    fireEvent.change(within(box).getByLabelText(t("gate.rules.target")), {
      target: { value: "foo|bar" },
    });
    pick(t("gate.text.how_label"), t("gate.text.how.retry"), box);
    fireEvent.change(within(box).getByLabelText(t("gate.text.cases")), {
      target: { value: "this has foo" },
    });
    fireEvent.click(
      within(box).getByRole("button", { name: t("gate.text.caseAdd") }),
    );
    fireEvent.click(
      within(box).getByRole("button", { name: t("gate.rules.save") }),
    );
    await waitFor(() => expect(api.called("POST /gate/rules")).toHaveLength(1));
    expect(api.called("POST /gate/rules")[0].body).toMatchObject({
      category: "text",
      action: "contains",
      target: "foo|bar",
      phase: "reply",
      how: "retry",
      cases: ["this has foo"],
    });
  });

  // FR-rule-10
  it("try_it_for_text_shows_what_the_rules_made_of_it", async () => {
    const api = fakeApi({
      "GET /gate/rules": list,
      "POST /gate/try_text": {
        text: "這是軟體",
        hits: [{ rule: 2, how: "fix", from: "这是软件", to: "這是軟體" }],
        retry: null,
        ask: null,
        flags: [],
        errors: [],
      },
    });
    render(<RulesPanel bot={1} />);
    await screen.findByText("git push*");
    fireEvent.change(screen.getByLabelText(t("gate.text.tryLabel")), {
      target: { value: "这是软件" },
    });
    fireEvent.click(
      screen.getByRole("button", { name: t("gate.text.tryRun") }),
    );
    expect(await screen.findByText(/这是软件 → 這是軟體/)).toBeTruthy();
    expect(api.called("POST /gate/try_text")[0].body).toMatchObject({
      bot: 1,
      phase: "reply",
    });
  });
});
