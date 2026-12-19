import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { getLang, t } from "../../../i18n";
import { fakeApi, reply } from "../../../lib/fakeApi.testutil";
import type { GateRule } from "../../../lib/gateApi";
import { actionText, categoryText, resultText } from "../../../lib/gateText";
import { pick } from "../../../ui/select.testutil";
import { resetToasts } from "../../../ui/toastStore";
import { RulesPanel } from "./RulesPanel";

afterEach(() => {
  cleanup();
  resetToasts();
});

const RULE: GateRule = {
  id: 4,
  bot_id: 1,
  category: "command",
  action: "run",
  target: "git push*",
  machine: "*",
  result: "block",
  note: "careful",
  enabled: true,
  hits: 2,
  last_hit_ms: 1_700_000_000_000,
  phase: "before",
  how: "",
  replace: "",
  status: "active",
  version: 1,
  can_restore: false,
  cases: [],
};

const rules = (...r: GateRule[]) => ({ rules: r });

describe("RulesPanel", () => {
  // FR-gate-20
  it("lists_rules_with_their_target_and_hit_count_and_the_empty_note", async () => {
    const api = fakeApi({ "GET /gate/rules": rules(RULE) });
    const { unmount } = render(<RulesPanel bot={1} />);
    expect(await screen.findByText("git push*")).toBeTruthy();
    const meta = screen.getByText(/careful/).textContent ?? "";
    expect(meta).toContain(t("gate.rules.hits", { n: 2 }));
    expect(meta).toContain(
      t("gate.rules.lastHit", {
        time: new Date(RULE.last_hit_ms ?? 0).toLocaleString(getLang()),
      }),
    );
    expect(api.called("GET /gate/rules")[0].url.searchParams.get("bot")).toBe(
      "1",
    );
    unmount();
    api.on("GET /gate/rules", rules());
    render(<RulesPanel bot={1} />);
    expect(await screen.findByText(t("gate.rules.empty"))).toBeTruthy();
  });

  it("template_and_mode_banners_follow_the_props", async () => {
    fakeApi({ "GET /gate/rules": rules() });
    const { rerender } = render(<RulesPanel bot={0} />);
    expect(await screen.findByText(t("gate.rules.templateTitle"))).toBeTruthy();
    rerender(<RulesPanel bot={1} mode="allow_all" />);
    expect(screen.getByText(t("gate.rules.modeAllowAll"))).toBeTruthy();
    rerender(<RulesPanel bot={1} mode="ask_all" />);
    expect(screen.getByText(t("gate.rules.modeAskAll"))).toBeTruthy();
  });

  it("a_failed_load_shows_an_error_line", async () => {
    fakeApi({ "GET /gate/rules": () => reply(500, {}) });
    render(<RulesPanel bot={1} />);
    expect(await screen.findByRole("alert")).toBeTruthy();
    expect(
      screen.getByRole("button", { name: t("common.retry") }),
    ).toBeTruthy();
  });

  it("the_switch_puts_the_rule_back_with_enabled_flipped", async () => {
    const api = fakeApi({
      "GET /gate/rules": rules(RULE),
      "PUT /gate/rules/:id": RULE,
    });
    render(<RulesPanel bot={1} />);
    fireEvent.click(await screen.findByRole("switch", { name: /git push/ }));
    await waitFor(() =>
      expect(api.called("PUT /gate/rules/:id")[0]?.body).toMatchObject({
        target: "git push*",
        enabled: false,
      }),
    );
    expect(api.called("PUT /gate/rules/:id")[0].path).toBe("/gate/rules/4");
  });

  it("removing_a_rule_deletes_it_and_reloads", async () => {
    const api = fakeApi({
      "GET /gate/rules": rules(RULE),
      "DELETE /gate/rules/:id": { ok: true },
    });
    render(<RulesPanel bot={1} />);
    fireEvent.click(
      await screen.findByRole("button", { name: t("common.more") }),
    );
    fireEvent.click(
      screen.getByRole("menuitem", {
        name: new RegExp(t("gate.rules.remove")),
      }),
    );
    await waitFor(() =>
      expect(api.called("DELETE /gate/rules/:id")).toHaveLength(1),
    );
    await waitFor(() =>
      expect(api.called("GET /gate/rules").length).toBeGreaterThan(1),
    );
  });

  it("adding_a_rule_posts_the_dialog_fields_for_this_bot", async () => {
    const api = fakeApi({
      "GET /gate/rules": rules(),
      "POST /gate/rules": RULE,
    });
    render(<RulesPanel bot={3} />);
    fireEvent.click(
      await screen.findByRole("button", { name: t("gate.rules.add") }),
    );
    const dlg = within(screen.getByRole("dialog"));
    const save = dlg.getByRole("button", {
      name: t("gate.rules.save"),
    }) as HTMLButtonElement;
    expect(save.disabled).toBe(true);
    const box = screen.getByRole("dialog");
    pick(t("gate.rules.category"), categoryText("command"), box);
    pick(t("gate.rules.result"), resultText("allow"), box);
    fireEvent.change(dlg.getByLabelText(t("gate.rules.target")), {
      target: { value: "ls *" },
    });
    fireEvent.click(save);
    await waitFor(() => expect(api.called("POST /gate/rules")).toHaveLength(1));
    const call = api.called("POST /gate/rules")[0];
    expect(call.url.searchParams.get("bot")).toBe("3");
    expect(call.body).toMatchObject({
      category: "command",
      target: "ls *",
      result: "allow",
      machine: "*",
      enabled: true,
    });
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  });

  it("editing_starts_from_the_rule_and_cancel_closes_without_saving", async () => {
    const api = fakeApi({
      "GET /gate/rules": rules(RULE),
      "PUT /gate/rules/:id": RULE,
    });
    render(<RulesPanel bot={1} />);
    fireEvent.click(
      await screen.findByRole("button", {
        name: new RegExp(t("gate.rules.edit")),
      }),
    );
    const target = screen.getByLabelText(
      t("gate.rules.target"),
    ) as HTMLInputElement;
    expect(target.value).toBe("git push*");
    fireEvent.click(screen.getByRole("button", { name: t("common.cancel") }));
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(api.called("PUT /gate/rules/:id")).toHaveLength(0);
    fireEvent.click(
      screen.getByRole("button", { name: new RegExp(t("gate.rules.edit")) }),
    );
    fireEvent.change(screen.getByLabelText(t("gate.rules.target")), {
      target: { value: "git pull*" },
    });
    fireEvent.click(screen.getByRole("button", { name: t("gate.rules.save") }));
    await waitFor(() =>
      expect(api.called("PUT /gate/rules/:id")[0]?.body).toMatchObject({
        target: "git pull*",
      }),
    );
  });
});

describe("TryBox", () => {
  const tried = (extra: object = {}) => ({
    outcome: "block",
    why: "rule",
    mode: "rules",
    rule: RULE,
    results: [],
    unreadable: null,
    ...extra,
  });

  it("asking_posts_the_action_and_names_the_rule_that_decided", async () => {
    const api = fakeApi({
      "GET /gate/rules": rules(),
      "POST /gate/try": tried(),
    });
    render(<RulesPanel bot={2} />);
    const box = await screen.findByLabelText(t("gate.try.title"), {
      selector: "input",
    });
    fireEvent.change(box, { target: { value: "git push origin" } });
    fireEvent.click(screen.getByRole("button", { name: t("gate.try.go") }));
    await waitFor(() =>
      expect(api.called("POST /gate/try")[0]?.body).toEqual({
        bot: 2,
        category: "command",
        action: "read",
        text: "git push origin",
      }),
    );
    expect(await screen.findByText(t("gate.try.block"))).toBeTruthy();
    expect(document.querySelector(".gate-try-result")?.textContent).toContain(
      "git push*",
    );
  });

  it("file_category_offers_an_action_and_several_results_are_listed", async () => {
    const api = fakeApi({
      "GET /gate/rules": rules(),
      "POST /gate/try": tried({
        outcome: "ask",
        why: "none",
        rule: null,
        results: [
          {
            category: "file",
            action: "write",
            target: "/a",
            outcome: "ask",
            rule: null,
          },
          {
            category: "file",
            action: "write",
            target: "/b",
            outcome: "allow",
            rule: RULE,
          },
        ],
      }),
    });
    render(<RulesPanel bot={1} />);
    await screen.findByLabelText(t("gate.try.title"), { selector: "input" });
    pick(t("gate.rules.category"), categoryText("file"));
    pick(t("gate.rules.action"), actionText("write"));
    fireEvent.change(
      screen.getByLabelText(t("gate.try.title"), { selector: "input" }),
      {
        target: { value: "/a" },
      },
    );
    fireEvent.click(screen.getByRole("button", { name: t("gate.try.go") }));
    expect(await screen.findByText("/b")).toBeTruthy();
    expect(api.called("POST /gate/try")[0].body).toMatchObject({
      category: "file",
      action: "write",
    });
  });

  // NFR-gate-5
  it("each_reason_is_worded_and_a_failure_shows_an_error", async () => {
    const api = fakeApi({
      "GET /gate/rules": rules(),
      "POST /gate/try": tried({
        why: "allow_all",
        rule: null,
        outcome: "allow",
      }),
    });
    render(<RulesPanel bot={1} />);
    const box = await screen.findByLabelText(t("gate.try.title"), {
      selector: "input",
    });
    const go = () =>
      fireEvent.click(screen.getByRole("button", { name: t("gate.try.go") }));
    fireEvent.change(box, { target: { value: "x" } });
    const cases: [object, string][] = [
      [
        { why: "allow_all", rule: null, outcome: "allow" },
        t("gate.try.allowAll"),
      ],
      [{ why: "ask_all", rule: null, outcome: "ask" }, t("gate.try.askAll")],
      [
        { why: "no_sandbox", rule: null, outcome: "ask" },
        t("gate.try.noSandbox"),
      ],
      [
        { why: "own_data", rule: null, outcome: "block" },
        t("gate.try.ownData"),
      ],
      [{ why: "none", rule: null, outcome: "ask" }, t("gate.try.noRule")],
    ];
    for (const [extra, text] of cases) {
      api.on("POST /gate/try", tried(extra));
      go();
      await waitFor(() =>
        expect(
          document.querySelector(".gate-try-result")?.textContent,
        ).toContain(text),
      );
    }
    api.on("POST /gate/try", () => reply(500, {}));
    go();
    await waitFor(() =>
      expect(document.querySelector(".gate-try .msg.bad")).not.toBeNull(),
    );
    expect(document.querySelector(".gate-try-result")).toBeNull();
  });
});
