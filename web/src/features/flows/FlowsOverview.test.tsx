import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Flow } from "../../lib/api/flows";
import { fakeApi, reply } from "../../lib/fakeApi.testutil";
import { bot } from "../../lib/fixtures.testutil";
import { pickOption, stubBrowser } from "../../ui/browser.testutil";
import { currentToasts, resetToasts } from "../../ui/toastStore";
import { FlowsOverview } from "./FlowsOverview";

const BOTS = [bot(2, { name: "研究助理" }), bot(5, { name: "寫作夥伴" })];

function makeFlow(
  id: number,
  name: string,
  botId: number | null,
  on: "manual" | "schedule" | "webhook" = "manual",
): Flow {
  return {
    id,
    name,
    created_ms: id,
    updated_ms: id,
    bot_ids: botId === null ? [] : [botId],
    step_count: 1,
    trigger_kind: on,
    schedule_paused: false,
    last_run_state: id === 1 ? "done" : null,
    last_run_ms: id === 1 ? 1000 : null,
    graph: {
      nodes: [
        { id: 1, x: 0, y: 0, type: "trigger", on },
        botId === null
          ? { id: 2, x: 300, y: 0, type: "prompt", text: "p" }
          : {
              id: 2,
              x: 300,
              y: 0,
              type: "bot",
              bot: botId,
              task: "t",
              files: false,
            },
      ],
      edges: [{ from: 1, to: 2 }],
      notes: [],
    },
  };
}

beforeEach(() => {
  window.location.hash = "#/automation";
  stubBrowser();
});
afterEach(() => {
  cleanup();
  resetToasts();
  vi.unstubAllGlobals();
});

describe("FlowsOverview", () => {
  it("categorises workflows by Bot, supports search, view toggle, row actions, and pagination", async () => {
    const all: Flow[] = [
      makeFlow(1, "每日晨報", 2, "schedule"),
      makeFlow(2, "每週摘要", 5, "manual"),
      makeFlow(3, "純提示流程", null, "webhook"),
    ];
    for (let i = 4; i <= 25; i++) {
      all.push(makeFlow(i, `巡檢任務 ${i}`, 2, "schedule"));
    }

    const api = fakeApi({
      "GET /flows": (_b: unknown, _p: unknown, url: URL) => {
        const botParam = url.searchParams.get("bot_id");
        const q = (url.searchParams.get("q") ?? "").toLowerCase();
        const trig = url.searchParams.get("trigger");
        const page = Number(url.searchParams.get("page") ?? "1");
        const pageSize = Number(url.searchParams.get("page_size") ?? "20");

        const base = all.filter((f) => {
          if (q && !f.name.toLowerCase().includes(q)) return false;
          if (trig && f.trigger_kind !== trig) return false;
          return true;
        });
        const botCounts: Record<string, number> = {};
        let unassigned = 0;
        for (const f of base) {
          const ids = f.bot_ids ?? [];
          if (ids.length === 0) unassigned++;
          else
            for (const id of ids)
              botCounts[String(id)] = (botCounts[String(id)] ?? 0) + 1;
        }
        const filtered = base.filter((f) => {
          if (!botParam || botParam === "all") return true;
          if (botParam === "none") return (f.bot_ids ?? []).length === 0;
          return (f.bot_ids ?? []).includes(Number(botParam));
        });
        const start = (page - 1) * pageSize;
        return {
          flows: filtered.slice(start, start + pageSize),
          total: filtered.length,
          all_total: all.length,
          page,
          page_size: pageSize,
          bot_counts: botCounts,
          unassigned_count: unassigned,
        };
      },
      "POST /flows/:id/run": { run_id: 99 },
      "DELETE /flows/:id": () => new Response(null, { status: 204 }),
      "POST /flows/:id/restore": all[0],
    });

    const onCreate = vi.fn();
    const onCopy = vi.fn();
    render(<FlowsOverview bots={BOTS} onCreate={onCreate} onCopy={onCopy} />);

    // First page shows grouped workflows and pagination bar (25 total, 20 per page -> 2 pages)
    expect(await screen.findByRole("link", { name: /每日晨報/ })).toBeTruthy();
    expect(screen.getByText("第 1 / 2 頁・共 25 個")).toBeTruthy();
    expect(
      screen.getByRole("link", { name: /每日晨報/ }).getAttribute("href"),
    ).toBe("#/automation/1");

    // Go to page 2
    fireEvent.click(screen.getByRole("button", { name: "下一頁" }));
    expect(await screen.findByText("第 2 / 2 頁・共 25 個")).toBeTruthy();
    expect(screen.getByRole("link", { name: /巡檢任務 25/ })).toBeTruthy();

    // Filter by unassigned Bot resets to page 1
    fireEvent.click(screen.getByRole("button", { name: /未指定 Bot/ }));
    expect(
      await screen.findByRole("link", { name: /純提示流程/ }),
    ).toBeTruthy();
    expect(screen.queryByText(/第 .* 頁/)).toBeNull();

    // Filter by specific Bot
    fireEvent.click(screen.getByRole("button", { name: /寫作夥伴/ }));
    expect(await screen.findByRole("link", { name: /每週摘要/ })).toBeTruthy();

    // Switch back to All and search
    fireEvent.click(screen.getByRole("button", { name: /全部/ }));
    fireEvent.change(screen.getByRole("searchbox", { name: "搜尋工作流" }), {
      target: { value: "不存在的流程" },
    });
    expect(await screen.findByText("沒有符合條件的工作流")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "清除篩選" }));
    expect(await screen.findByRole("link", { name: /每日晨報/ })).toBeTruthy();

    // Run button on row
    fireEvent.click(screen.getAllByRole("button", { name: "執行" })[0]);
    await waitFor(() =>
      expect(api.called("POST /flows/:id/run")).toHaveLength(1),
    );

    // Delete with undo from row menu
    fireEvent.click(screen.getAllByRole("button", { name: "更多" })[0]);
    fireEvent.click(screen.getByRole("menuitem", { name: "刪除工作流" }));
    fireEvent.click(screen.getByRole("button", { name: "刪除" }));
    await waitFor(() =>
      expect(api.called("DELETE /flows/:id")).toHaveLength(1),
    );
    expect(currentToasts()[0]?.undo).toBeTypeOf("function");
    currentToasts()[0]?.undo?.();
    await waitFor(() =>
      expect(api.called("POST /flows/:id/restore")).toHaveLength(1),
    );
  });

  const few = [
    makeFlow(1, "每日晨報", 2, "schedule"),
    makeFlow(2, "每週摘要", 5, "manual"),
  ];
  const item = async (row: number, name: string) => {
    fireEvent.click(
      (await screen.findAllByRole("button", { name: "更多" }))[row],
    );
    fireEvent.click(screen.getByRole("menuitem", { name }));
  };
  const show = (extra: Record<string, unknown> = {}) => {
    const api = fakeApi({ "GET /flows": { flows: few }, ...extra });
    const onCopy = vi.fn();
    render(<FlowsOverview bots={BOTS} onCreate={vi.fn()} onCopy={onCopy} />);
    return { api, onCopy };
  };

  it("renames, copies and opens a workflow from its row", async () => {
    const { api, onCopy } = show({
      "PUT /flows/:id": (b: unknown) => {
        few[1] = { ...few[1], ...(b as object) };
        return few[1];
      },
    });
    await item(1, "重新命名");
    const name = screen.getByRole("textbox", { name: "名稱" });
    expect((name as HTMLInputElement).value).toBe("每週摘要");
    fireEvent.change(name, { target: { value: "月報" } });
    fireEvent.click(screen.getByRole("button", { name: "儲存" }));
    expect(await screen.findByRole("link", { name: /月報/ })).toBeTruthy();
    const [put] = api.called("PUT /flows/:id");
    expect(put.path).toBe("/flows/2");
    expect(put.body).toEqual({ name: "月報", graph: few[1].graph });
    await item(0, "建立副本");
    expect(onCopy).toHaveBeenCalledWith(few[0]);
    await item(0, "打開畫布");
    expect(window.location.hash).toBe("#/automation/1");
  });

  it("filters by how a workflow starts, and shows one list instead of groups", async () => {
    show();
    const titles = () =>
      screen.getAllByRole("heading", { level: 2 }).map((h) => h.textContent);
    await screen.findByRole("link", { name: /每日晨報/ });
    expect(titles()).toEqual(["研究助理", "寫作夥伴"]);
    fireEvent.click(screen.getByRole("radio", { name: "清單" }));
    expect(titles()).toEqual(["工作流"]);
    pickOption("觸發方式", "定時");
    await waitFor(() => expect(screen.getAllByRole("link")).toHaveLength(1));
    expect(screen.getByRole("link", { name: /每日晨報/ })).toBeTruthy();
  });

  it("says why a run or a delete was refused, and keeps the workflow", async () => {
    show({
      "POST /flows/:id/run": () =>
        reply(400, { error: "x", code: "flow_no_steps" }),
      "DELETE /flows/:id": () => reply(500, {}),
    });
    await screen.findByRole("link", { name: /每日晨報/ });
    fireEvent.click(screen.getAllByRole("button", { name: "執行" })[0]);
    await waitFor(() =>
      expect(currentToasts()[0]?.text).toContain("這個工作流還沒有步驟"),
    );
    resetToasts();
    await item(0, "刪除工作流");
    fireEvent.click(screen.getByRole("button", { name: "刪除" }));
    await waitFor(() => expect(currentToasts()).toHaveLength(1));
    expect(currentToasts()[0].undo).toBeUndefined();
    expect(screen.getByRole("link", { name: /每日晨報/ })).toBeTruthy();
  });
});
