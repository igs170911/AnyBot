import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { t } from "../i18n";
import type { AgentTemplate, AgentTest } from "../lib/api";
import { AgentCardGrid, AgentResult } from "./AgentCards";

afterEach(cleanup);

const agent = (
  kind: string,
  over: Partial<AgentTemplate> = {},
): AgentTemplate => ({
  kind,
  name: kind.toUpperCase(),
  command: kind,
  program: `${kind}-bin`,
  login: `${kind} login`,
  downloads: false,
  installed: true,
  ...over,
});
const result = (
  state: AgentTest["state"],
  over: Partial<AgentTest> = {},
): AgentTest => ({
  state,
  level: "B",
  agent: null,
  message: "boom",
  ...over,
});

describe("AgentResult", () => {
  it.each([
    ["ok", t("ui.agent.okLevel", { level: "B" }), "msg ok"],
    ["missing", t("ui.agent.missing"), "msg bad"],
    ["login", t("ui.agent.login"), "msg bad"],
    ["error", t("ui.agent.error"), "msg bad"],
  ] as const)("%s_state_reads_and_colours_correctly", (state, text, cls) => {
    const { container } = render(<AgentResult r={result(state)} />);
    expect(container.textContent).toBe(text);
    expect(container.firstElementChild?.className).toBe(cls);
  });
});

function grid(
  results: Record<string, AgentTest>,
  extra: Partial<Parameters<typeof AgentCardGrid>[0]> = {},
) {
  const onPick = vi.fn();
  const onAct = vi.fn();
  const agents = [
    agent("claude"),
    agent("codex", { installed: false, downloads: true }),
  ];
  const view = render(
    <AgentCardGrid
      agents={agents}
      chosen="claude"
      results={results}
      onPick={onPick}
      onAct={onAct}
      {...extra}
    />,
  );
  return { onPick, onAct, agents, ...view };
}

describe("AgentCardGrid", () => {
  it("untested_cards_say_whether_the_program_was_found_and_an_uninstalled_one_cannot_be_added", () => {
    grid({});
    expect(screen.getByText(t("ui.agent.installed"))).toBeTruthy();
    expect(screen.getByText("claude-bin")).toBeTruthy();
    expect(screen.getByText(t("ui.agent.downloads"))).toBeTruthy();
    const adds = screen.getAllByRole("button", { name: t("ui.agent.add") });
    expect(adds.map((b) => (b as HTMLButtonElement).disabled)).toEqual([
      false,
      true,
    ]);
    expect(
      screen
        .getByText("CLAUDE")
        .closest("button")
        ?.getAttribute("aria-pressed"),
    ).toBe("true");
    expect(
      screen.getByText("CODEX").closest("button")?.getAttribute("aria-pressed"),
    ).toBe("false");
  });

  it("picking_and_acting_report_the_agent", () => {
    const { onPick, onAct, agents } = grid({});
    fireEvent.click(screen.getByText("CODEX"));
    expect(onPick).toHaveBeenCalledWith(agents[1]);
    fireEvent.click(
      screen.getAllByRole("button", { name: t("ui.agent.add") })[0],
    );
    expect(onAct).toHaveBeenCalledWith(agents[0]);
  });

  it("a_passed_test_says_what_the_level_can_do_and_offers_a_retest", () => {
    grid({ claude: result("ok", { level: "A" }) });
    expect(screen.getByText(t("ui.agent.ok"))).toBeTruthy();
    expect(
      screen.getByText(
        t("ui.agent.addedOk", { level: "A", what: t("ui.agent.whatA") }),
      ),
    ).toBeTruthy();
    expect(
      screen.getByRole("button", { name: t("ui.agent.retest") }).className,
    ).toContain("outline");
  });

  it("a_login_result_shows_the_login_command", () => {
    grid({ claude: result("login") });
    expect(screen.getByText("claude login")).toBeTruthy();
    expect(
      screen.getByText(t("ui.agent.login"), { selector: ".pill" }),
    ).toBeTruthy();
    expect(
      screen.getAllByRole("button", { name: t("ui.agent.again") }),
    ).toHaveLength(1);
  });

  it("an_error_result_shows_the_message_and_missing_result_the_missing_pill", () => {
    grid({
      claude: result("error", { message: "壞掉了" }),
      codex: result("missing"),
    });
    expect(screen.getByText("壞掉了")).toBeTruthy();
    expect(
      screen.getByText(t("ui.agent.error"), { selector: ".pill" }),
    ).toBeTruthy();
    expect(
      screen.getByText(t("ui.agent.missing"), { selector: ".pill" }),
    ).toBeTruthy();
    expect(
      screen.getAllByRole("button", { name: t("ui.agent.again") }),
    ).toHaveLength(2);
  });

  it("a_found_program_whose_adapter_cannot_start_says_node_is_missing_not_the_program", () => {
    const claude = agent("claude", { downloads: true });
    grid({ claude: result("missing") }, { agents: [claude] });
    expect(
      screen.getByText(t("ui.agent.noNode"), { selector: ".pill" }),
    ).toBeTruthy();
    expect(
      screen.getByText(t("ui.agent.noNodeHint", { name: "CLAUDE" })),
    ).toBeTruthy();
    expect(screen.queryByText(t("ui.agent.missing"))).toBeNull();
  });

  it("disabled_locks_every_button_and_no_onAct_means_no_action_button", () => {
    const { unmount } = grid({}, { disabled: true });
    for (const b of screen.getAllByRole("button"))
      expect((b as HTMLButtonElement).disabled).toBe(true);
    unmount();
    const { container } = render(
      <AgentCardGrid
        agents={[agent("claude")]}
        chosen={null}
        results={{}}
        onPick={() => {}}
      />,
    );
    expect(container.querySelectorAll("button")).toHaveLength(1);
  });
});
