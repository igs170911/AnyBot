//! A workflow page that cannot read something says so and offers retry; it never looks empty instead.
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
import { emit } from "../../lib/events.testutil";
import { type FakeApi, fakeApi, reply } from "../../lib/fakeApi.testutil";
import { stubBrowser } from "../../ui/browser.testutil";
import { resetToasts } from "../../ui/toastStore";

vi.mock(
  "../../lib/eventStream",
  async () => (await import("../../lib/events.testutil")).eventStreamMock,
);

import { FlowsPage } from "./FlowsPage";
import { RunLog } from "./RunLog";
import { Versions } from "./Versions";

let phone = false;
beforeEach(() => {
  phone = false;
  stubBrowser();
  vi.stubGlobal("matchMedia", () => ({
    matches: phone,
    addEventListener() {},
    removeEventListener() {},
  }));
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe() {}
      disconnect() {}
      unobserve() {}
    },
  );
});
afterEach(() => {
  cleanup();
  resetToasts();
  vi.unstubAllGlobals();
});

const graph: Graph = {
  nodes: [{ id: 1, x: 0, y: 0, type: "trigger", on: "manual" }],
  edges: [],
  notes: [],
};
const flow = { id: 3, name: "Morning", graph, created_ms: 1, updated_ms: 1 };
const run = (id: number) => ({
  id,
  flow_id: 3,
  by: "manual",
  state: "done",
  why: `run ${id}`,
  input: "",
  created_ms: 1,
  started_ms: 1,
  ended_ms: 2,
  steps: [],
});
const down = () => reply(500, { error: "x" });

/** Everything reads fine except `route`, until `mend` is called. */
function broken(route: string): { api: FakeApi; mend: () => void } {
  const good: Record<string, unknown> = {
    "GET /flows": { flows: [flow] },
    "GET /flows/:id": flow,
    "GET /flows/:id/runs": { runs: [run(9)] },
    "GET /flows/:id/versions": {
      versions: [{ id: 1, at_ms: 1, name: "Old one", reason: "idle" }],
    },
    "GET /providers": { providers: [] },
  };
  const api = fakeApi({ ...good, [route]: down });
  return { api, mend: () => api.on(route, good[route]) };
}
const retry = () =>
  fireEvent.click(screen.getByRole("button", { name: t("common.retry") }));

describe("workflows that cannot be read", () => {
  for (const small of [false, true])
    it(`the ${small ? "phone" : "overview"} page says so instead of 「還沒有工作流」`, async () => {
      phone = small;
      const { mend } = broken("GET /flows");
      render(<FlowsPage bots={[]} />);
      await screen.findByText(t("flows.loadFailed"));
      expect(screen.queryByText(t("flows.empty"))).toBeNull();
      mend();
      retry();
      await screen.findAllByText("Morning");
      expect(screen.queryByText(t("flows.loadFailed"))).toBeNull();
    });

  it("a canvas whose workflow cannot be read says so and opens after retry", async () => {
    const { mend } = broken("GET /flows/:id");
    render(<FlowsPage bots={[]} flowId={3} />);
    await screen.findByText(t("flows.oneFailed"));
    mend();
    retry();
    await waitFor(() =>
      expect(
        screen.getByRole("button", { name: t("flows.menu") }).textContent,
      ).toContain("Morning"),
    );
    expect(screen.queryByText(t("flows.oneFailed"))).toBeNull();
  });

  it("the list being down does not keep a workflow from opening", async () => {
    broken("GET /flows");
    render(<FlowsPage bots={[]} flowId={3} />);
    await waitFor(() =>
      expect(
        screen.getByRole("button", { name: t("flows.menu") }).textContent,
      ).toContain("Morning"),
    );
  });

  it("the versions say so instead of being none", async () => {
    const { mend } = broken("GET /flows/:id/versions");
    render(<Versions flowId={3} close={() => {}} restored={() => {}} />);
    await screen.findByText(t("flows.versionsFailed"));
    expect(screen.queryByText(t("flows.noVersions"))).toBeNull();
    mend();
    retry();
    await screen.findByText(/Old one/);
  });

  it("the run log says so, and keeps what it shows when it fails later", async () => {
    const { api, mend } = broken("GET /flows/:id/runs");
    render(<RunLog flowId={3} graph={graph} bots={[]} close={() => {}} />);
    await screen.findByText(t("flows.runsFailed"));
    expect(screen.queryByText(t("flows.noRuns"))).toBeNull();
    mend();
    retry();
    await screen.findByText("run 9");
    api.on("GET /flows/:id/runs", down);
    act(() => emit("flow.step", {}));
    await screen.findByText(t("flows.runsFailed"));
    screen.getByText("run 9");
  });

  it("a run going on does not fold the pages already opened", async () => {
    const all = Array.from({ length: 30 }, (_, i) => run(100 - i));
    const api = fakeApi({
      "GET /flows/:id/runs": (_b: unknown, _p: unknown, url: URL) => {
        const before = Number(url.searchParams.get("before") ?? 999);
        return { runs: all.filter((r) => r.id < before).slice(0, 20) };
      },
    });
    render(<RunLog flowId={3} graph={graph} bots={[]} close={() => {}} />);
    await screen.findByText("run 100");
    fireEvent.click(screen.getByRole("button", { name: t("flows.more") }));
    await screen.findByText("run 71");
    act(() => emit("flow.step", {}));
    await waitFor(() =>
      expect(api.called("GET /flows/:id/runs")).toHaveLength(4),
    );
    await act(async () => {});
    screen.getByText("run 71");
    screen.getByText("run 100");
  });
});
