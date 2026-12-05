import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { t } from "../../i18n";
import type { FlowNode, Graph } from "../../lib/api/flows";
import { fakeApi } from "../../lib/fakeApi.testutil";
import { cardText } from "./cardText";
import { FlowCard } from "./FlowCard";
import { setTrigger } from "./graphEdit";
import { Inspector } from "./Inspector";
import { GROUPS, paletteName } from "./NodePalette";
import { TRIGGERS } from "./triggers";

afterEach(cleanup);

const timed: FlowNode = {
  id: 1,
  x: 0,
  y: 0,
  type: "trigger",
  on: "schedule",
  rule: { freq: "days", time: "08:30" },
  missed: "once",
};
const g: Graph = {
  nodes: [{ id: 1, x: 0, y: 0, type: "trigger", on: "manual" }],
  edges: [],
  notes: [],
};

describe("the 定時 trigger on the canvas", () => {
  // FR-sch-1
  it("is a line of the trigger group and turns the one trigger timed or back", () => {
    expect(GROUPS[0].kinds).toEqual(["trigger"]);
    expect(TRIGGERS).toEqual(["manual", "schedule", "webhook"]);
    expect(paletteName({ kind: "trigger", on: "schedule" })).toBe("定時");
    const on = setTrigger(g, 1, "schedule").nodes[0];
    expect(on).toMatchObject({ on: "schedule", missed: "once" });
    expect(on.type === "trigger" && on.rule?.freq).toBe("weeks");
    const kept = setTrigger({ ...g, nodes: [timed] }, 1, "schedule").nodes[0];
    expect(kept).toBe(timed);
    expect(setTrigger({ ...g, nodes: [timed] }, 1, "manual").nodes[0]).toEqual({
      id: 1,
      x: 0,
      y: 0,
      type: "trigger",
      on: "manual",
    });
  });

  // FR-sch-2, FR-sch-15
  it("the card says how it repeats and when it runs next", async () => {
    fakeApi({ "POST /schedule/next": { next_ms: Date.now() + 60_000 } });
    expect(cardText(timed, []).title).toBe("每天 08:30");
    render(
      <FlowCard
        node={timed}
        text={cardText(timed, [])}
        bots={[]}
        selected={false}
        faded={false}
      />,
    );
    expect(await screen.findByText(/^下次 今天|^下次 明天/)).toBeTruthy();
  });

  // FR-sch-2
  it("its settings edit the rule with the 「＋ 排程」 editor", async () => {
    fakeApi({
      "POST /schedule/next": { next_ms: new Date(2026, 11, 17, 9).getTime() },
    });
    const patch = vi.fn();
    render(
      <Inspector
        flowId={3}
        node={timed}
        bots={[]}
        providers={[]}
        patch={patch}
        duplicate={vi.fn()}
        remove={vi.fn()}
        close={vi.fn()}
      />,
    );
    expect(await screen.findByText("下次：12/17（四）09:00")).toBeTruthy();
    fireEvent.click(screen.getByText(t("schedule.form.freq.weeks")));
    await waitFor(() => expect(patch).toHaveBeenCalled());
    expect(patch.mock.calls[0][0].rule.freq).toBe("weeks");
  });
});
