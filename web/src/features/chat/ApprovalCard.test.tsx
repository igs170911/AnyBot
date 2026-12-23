import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { type Key, t } from "../../i18n";
import type { ApprovalCardData } from "../../lib/chatTypes";
import { fakeApi, reply } from "../../lib/fakeApi.testutil";
import { ApprovalCard } from "./ApprovalCard";
import { TurnCard } from "./LoopCards";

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
  // FR-chat-17
  it("offers allow-always when saving a rule would help", () => {
    render(<ApprovalCard card={card()} turnId={1} botName="Bot" />);
    expect(always()).not.toBeNull();
  });

  // FR-files-17
  it("an_opaque_shell_says_the_commands_inside_are_not_checked_one_by_one", () => {
    render(
      <ApprovalCard
        card={card({ why: "unreadable", unreadable: "shell", shown: "bash" })}
        turnId={1}
        botName="Bot"
      />,
    );
    expect(
      screen.getByText(t("gate.unreadable.shell"), { exact: false }),
    ).not.toBeNull();
  });

  // FR-sec-15
  it("a phishing warning shows in red and offers no allow-always", () => {
    render(
      <ApprovalCard
        card={card({ warning: "phishing" })}
        turnId={1}
        botName="Bot"
      />,
    );
    expect(screen.getByRole("alert").textContent).toBe(t("gate.card.phishing"));
    expect(always()).toBeNull();
  });

  // FR-sec-15: a login typed on the screen where no address can be read
  it("an unknown site says so in red and offers no allow-always", () => {
    render(
      <ApprovalCard
        card={card({ warning: "unknown_site" })}
        turnId={1}
        botName="Bot"
      />,
    );
    expect(screen.getByRole("alert").textContent).toBe(
      t("gate.card.unknownSite"),
    );
    expect(always()).toBeNull();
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

  it("allow_always_shows_the_drafted_rule_and_saves_the_edited_target", async () => {
    const api = fakeApi({ "POST /gate/answer": { ok: true } });
    render(<ApprovalCard card={card()} turnId={4} botName="Bot" />);
    fireEvent.click(always() as HTMLElement);
    const target = screen.getByLabelText(t("gate.card.target"));
    fireEvent.change(target, { target: { value: "rm -rf dist" } });
    fireEvent.click(
      screen.getByRole("button", { name: t("gate.card.saveAllow") }),
    );
    await waitFor(() =>
      expect(api.called("POST /gate/answer")).toHaveLength(1),
    );
    const body = api.called("POST /gate/answer")[0].body as {
      choice: string;
      rules: { target: string }[];
    };
    expect(body.choice).toBe("allow_always");
    expect(body.rules[0].target).toContain("rm -rf dist");
  });

  it("back_returns_from_the_draft_to_the_four_buttons", () => {
    render(<ApprovalCard card={card()} turnId={4} botName="Bot" />);
    fireEvent.click(
      screen.getByRole("button", { name: t("gate.card.denyAlways") }),
    );
    fireEvent.click(screen.getByRole("button", { name: t("gate.card.back") }));
    expect(always()).not.toBeNull();
  });

  it("a_failed_answer_shows_an_error_and_enables_the_buttons_again", async () => {
    fakeApi({ "POST /gate/answer": () => reply(500, { error: "gone" }) });
    render(<ApprovalCard card={card()} turnId={4} botName="Bot" />);
    const deny = screen.getByRole("button", { name: t("gate.card.denyOnce") });
    fireEvent.click(deny);
    await waitFor(() =>
      expect(document.querySelector(".gate-error")).not.toBeNull(),
    );
    expect((deny as HTMLButtonElement).disabled).toBe(false);
  });

  // FR-scr-10
  it("a_screen_action_shows_the_app_and_the_text_on_the_button", () => {
    const a = {
      category: "screen",
      action: "operate",
      target: "shop",
      text: "pay now",
      outcome: "ask",
    };
    render(
      <ApprovalCard
        card={card({ tool: "computer", shown: "shop", actions: [a] })}
        turnId={1}
        botName="Bot"
      />,
    );
    expect(
      screen.getByText("shop", { selector: "code.gate-shown" }),
    ).not.toBeNull();
    expect(
      screen.getByText(
        t("gate.doing.screen_operate_text", { text: "pay now" }),
        {
          exact: false,
        },
      ),
    ).not.toBeNull();
  });

  // the next card can take the last one's place with nothing drawn between them
  it("the card after an answered one can be answered, and shows its own rule", async () => {
    const api = fakeApi({ "POST /gate/answer": { ok: true } });
    const shown = (id: string, target: string) => (
      <TurnCard
        card={card({
          id,
          shown: target,
          drafts: [
            { category: "shell", action: "run", target, machine: "this" },
          ],
        })}
        turnId={1}
        botName="Bot"
        onDecide={() => {}}
      />
    );
    const press = (key: Key) =>
      fireEvent.click(screen.getByRole("button", { name: t(key) }));
    const { rerender } = render(shown("a1", "rm -rf build"));
    press("gate.card.denyOnce");
    await waitFor(() =>
      expect(api.called("POST /gate/answer")).toHaveLength(1),
    );
    rerender(shown("a2", "ls"));
    press("gate.card.allowAlways");
    expect(
      (screen.getByLabelText(t("gate.card.target")) as HTMLInputElement).value,
    ).toBe("ls");
    press("gate.card.saveAllow");
    await waitFor(() =>
      expect(api.called("POST /gate/answer")[1]?.body).toMatchObject({
        call_id: "a2",
        rules: [{ target: "ls" }],
      }),
    );
  });
});
