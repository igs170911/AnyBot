import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { t } from "../../i18n";
import type { Graph } from "../../lib/api/flows";
import { fakeApi, reply } from "../../lib/fakeApi.testutil";
import { bot } from "../../lib/fixtures.testutil";
import { setScheduleDraft } from "../../lib/scheduleDraft";
import { pickOption, stubBrowser } from "../../ui/browser.testutil";

vi.mock(
  "../../lib/eventStream",
  async () => (await import("../../lib/events.testutil")).eventStreamMock,
);

import { NOW, sched } from "./fixtures.testutil";
import { formFromSchedule, newForm } from "./formRule";
import { ScheduleCard } from "./ScheduleCard";
import { ScheduleForm } from "./ScheduleForm";
import { SchedulePage } from "./SchedulePage";

const BOTS = [bot(2, { name: "研究助理" }), bot(3, { name: "寫作夥伴" })];

beforeEach(() => {
  vi.useFakeTimers({ toFake: ["Date"] });
  vi.setSystemTime(NOW);
  stubBrowser();
});
afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

describe("ScheduleForm", () => {
  // FR-sch-18, FR-sch-1
  it("shows the next time live and creates the two-card workflow", async () => {
    const api = fakeApi();
    api.on("POST /schedule/next", () => ({
      next_ms: new Date(2026, 11, 17, 9).getTime(),
    }));
    api.on("POST /flows", (b: unknown) => ({
      id: 7,
      ...(b as object),
      created_ms: 1,
      updated_ms: 1,
    }));
    const close = vi.fn();
    render(<ScheduleForm bots={BOTS} start={newForm(NOW)} onClose={close} />);
    expect(await screen.findByText("下次：12/17（四）09:00")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "建立" }));
    expect(await screen.findByText("先選一個 Bot")).toBeTruthy();
    expect(api.called("POST /flows")).toHaveLength(0);
    pickOption("誰", "研究助理");
    fireEvent.change(screen.getByRole("textbox", { name: "做什麼" }), {
      target: { value: "查競品價格" },
    });
    fireEvent.click(screen.getByRole("button", { name: "四" }));
    await waitFor(() => {
      const last = api.called("POST /schedule/next").at(-1);
      expect(last?.body).toEqual({
        rule: { freq: "weeks", days: ["tu", "th"], time: "09:00" },
      });
    });
    fireEvent.click(screen.getByRole("button", { name: "建立" }));
    await waitFor(() => expect(close).toHaveBeenCalled());
    const body = api.called("POST /flows")[0].body as {
      name: string;
      graph: { nodes: unknown[] };
    };
    expect(body.name).toBe("查競品價格");
    expect(body.graph.nodes).toHaveLength(2);
  });

  // FR-sch-3
  it("says what is wrong with the rule in red", async () => {
    const api = fakeApi();
    api.on("POST /schedule/next", () =>
      reply(400, {
        error: "每週要選至少一天",
        code: "flow_rule_no_days",
        params: {},
      }),
    );
    render(
      <ScheduleForm
        bots={BOTS}
        start={{ ...newForm(NOW), days: [] }}
        onClose={() => {}}
      />,
    );
    expect(await screen.findByText("每週要選至少一天")).toBeTruthy();
  });

  // FR-sch-19
  it("「排程這則」 opens the form with the Bot and the words", async () => {
    const api = fakeApi();
    api.on("GET /schedule", () => ({
      now_ms: NOW,
      schedules: [],
      runs: [],
    }));
    api.on("POST /schedule/next", () => ({ next_ms: NOW + 3_600_000 }));
    setScheduleDraft({ bot: 3, task: "整理客訴" });
    render(<SchedulePage bots={BOTS} />);
    expect(await screen.findByRole("dialog", { name: "新排程" })).toBeTruthy();
    expect(
      (screen.getByRole("textbox", { name: "做什麼" }) as HTMLTextAreaElement)
        .value,
    ).toBe("整理客訴");
    expect(screen.getByRole("button", { name: "誰" }).textContent).toContain(
      "寫作夥伴",
    );
  });
});

describe("the page with no schedule yet", () => {
  it("an_example_opens_the_form_with_its_words_its_time_and_the_only_bot", async () => {
    const api = fakeApi();
    api.on("GET /schedule", () => ({
      now_ms: NOW,
      schedules: [],
      runs: [],
    }));
    api.on("POST /schedule/next", () => ({ next_ms: NOW + 3_600_000 }));
    render(<SchedulePage bots={BOTS.slice(0, 1)} />);
    fireEvent.click(await screen.findByText(t("schedule.idea.newsTitle")));
    expect(
      (
        (await screen.findByRole("textbox", {
          name: "做什麼",
        })) as HTMLTextAreaElement
      ).value,
    ).toBe(t("schedule.idea.news"));
    expect(screen.getByRole("button", { name: "誰" }).textContent).toContain(
      BOTS[0]?.name,
    );
    await waitFor(() =>
      expect(
        JSON.stringify(api.called("POST /schedule/next").at(-1)?.body),
      ).toMatch(/"days".*"08:00"/),
    );
  });
});

describe("ScheduleForm editing a workflow", () => {
  const trigger = {
    id: 1,
    x: 0,
    y: 0,
    type: "trigger",
    on: "schedule",
    rule: { freq: "days", time: "07:30" },
  };
  const words = { id: 2, x: 1, y: 0, type: "bot", bot: 2, task: "news" };
  const out = { id: 3, x: 2, y: 0, type: "output", text: "" };
  const flow = (nodes: object[]) => ({
    id: 1,
    name: "brief",
    graph: { nodes, edges: [{ from: 1, to: nodes.length }], notes: [] },
    created_ms: 1,
    updated_ms: 1,
  });
  const open = (nodes: object[], load?: () => unknown) => {
    const api = fakeApi({
      "POST /schedule/next": { next_ms: NOW },
      "GET /flows/:id": load ?? (() => flow(nodes)),
      "PUT /flows/:id": flow(nodes),
    });
    const s = sched();
    render(
      <ScheduleForm
        bots={BOTS}
        start={formFromSchedule(s, NOW)}
        editing={s}
        onClose={() => {}}
      />,
    );
    return api;
  };
  const save = () =>
    screen.getByRole("button", { name: "儲存" }) as HTMLButtonElement;
  const put = (api: ReturnType<typeof fakeApi>) =>
    api.called("PUT /flows/:id").map((c) => c.body as { graph: Graph });

  it("cannot save before the workflow is there", async () => {
    const api = open([], () => new Promise(() => {}));
    await act(async () => fireEvent.click(save()));
    expect(put(api)).toHaveLength(0);
    expect(save().disabled).toBe(true);
  });

  it("a failed load says so, tries again, and never saves a new workflow over it", async () => {
    let broken = true;
    const api = open([], () =>
      broken ? reply(500, {}) : flow([trigger, words, out]),
    );
    expect(await screen.findByText("這個排程讀不到")).toBeTruthy();
    await act(async () => fireEvent.click(save()));
    expect(put(api)).toHaveLength(0);
    broken = false;
    fireEvent.click(screen.getByRole("button", { name: "重試" }));
    await waitFor(() => expect(save().disabled).toBe(false));
    await act(async () => fireEvent.click(save()));
    expect(put(api)[0].graph.nodes.map((n) => n.id)).toEqual([1, 2, 3]);
  });

  it("a workflow without a Bot card only asks when, and keeps its cards", async () => {
    const model = { id: 2, x: 1, y: 0, type: "model", prompt: "hi" };
    const api = open([trigger, model, out]);
    expect(
      await screen.findByText("這個工作流沒有 Bot 卡片，這裡只改時間"),
    ).toBeTruthy();
    expect(screen.queryByRole("textbox", { name: "做什麼" })).toBeNull();
    fireEvent.change(screen.getByLabelText("時間"), {
      target: { value: "08:15" },
    });
    await act(async () => fireEvent.click(save()));
    const { nodes } = put(api)[0].graph;
    expect(nodes.map((n) => n.type)).toEqual(["trigger", "model", "output"]);
    expect(nodes[0]).toMatchObject({ rule: { freq: "days", time: "08:15" } });
  });
});

describe("ScheduleCard", () => {
  // FR-sch-17, FR-sch-12, FR-sch-9
  it("shows the schedule and runs it now, pauses it, opens the chat and canvas", async () => {
    const api = fakeApi();
    api.on("GET /flows/:id/runs", () => ({
      runs: [
        {
          id: 5,
          flow_id: 1,
          by: "schedule",
          state: "done",
          why: null,
          input: "",
          created_ms: NOW - 3_600_000,
          started_ms: NOW - 3_600_000,
          ended_ms: NOW,
          steps: [
            {
              node: 2,
              state: "done",
              output: "",
              files: [],
              thread_id: 44,
              port: null,
              why: null,
              started_ms: null,
              ended_ms: null,
              ms: null,
            },
          ],
        },
      ],
    }));
    api.on("POST /flows/:id/run", () => ({ run_id: 6 }));
    api.on("POST /flows/:id/pause", () => ({
      schedule: { next_ms: null, paused: true, paused_why: "", last_ms: null },
    }));
    const close = vi.fn();
    render(
      <ScheduleCard schedule={sched()} bots={BOTS} now={NOW} onClose={close} />,
    );
    expect(screen.getByText("研究助理")).toBeTruthy();
    expect(screen.getByText("每天")).toBeTruthy();
    expect(screen.getByText("news")).toBeTruthy();
    expect(await screen.findByText("完成 · 今天 09:00")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "打開對話" }));
    expect(window.location.hash).toBe("#/chat/2/44");
    fireEvent.click(screen.getByRole("button", { name: "打開畫布" }));
    expect(window.location.hash).toBe("#/automation/1");
    await act(async () =>
      fireEvent.click(screen.getByRole("button", { name: "現在跑一次" })),
    );
    expect(api.called("POST /flows/:id/run")).toHaveLength(1);
    await act(async () =>
      fireEvent.click(screen.getByRole("button", { name: "暫停" })),
    );
    expect(api.called("POST /flows/:id/pause")).toHaveLength(1);
    expect(close).toHaveBeenCalledTimes(2);
  });

  it("a paused schedule offers 繼續 and says why", () => {
    fakeApi().on("GET /flows/:id/runs", () => ({ runs: [] }));
    render(
      <ScheduleCard
        schedule={sched({
          paused: true,
          paused_why: '@i18n:{"code":"flow_bot_gone","params":{}}',
        })}
        bots={BOTS}
        now={NOW}
        onClose={() => {}}
      />,
    );
    expect(screen.getByRole("button", { name: "繼續" })).toBeTruthy();
    expect(screen.getByText(/已暫停/)).toBeTruthy();
  });

  it("offers edit and delete buttons when callbacks are supplied", () => {
    fakeApi().on("GET /flows/:id/runs", () => ({ runs: [] }));
    const onClose = vi.fn();
    const onEdit = vi.fn();
    const onDelete = vi.fn();
    const s = sched();
    render(
      <ScheduleCard
        schedule={s}
        bots={BOTS}
        now={NOW}
        onClose={onClose}
        onEdit={onEdit}
        onDelete={onDelete}
      />,
    );
    fireEvent.click(screen.getByRole("button", { name: "編輯" }));
    expect(onEdit).toHaveBeenCalledWith(s);
    fireEvent.click(screen.getByRole("button", { name: "刪除" }));
    expect(onDelete).toHaveBeenCalledWith(s);
    expect(onClose).toHaveBeenCalledTimes(2);
  });
});
