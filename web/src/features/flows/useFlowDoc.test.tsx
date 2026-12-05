import { act, renderHook, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { fakeApi, reply } from "../../lib/fakeApi.testutil";
import { IDLE_MS, SAVE_MS, useFlowDoc } from "./useFlowDoc";

const graph = {
  nodes: [{ id: 1, x: 0, y: 0, type: "trigger" }],
  edges: [],
  notes: [],
};
const flow = (updated_ms: number, extra = {}) => ({
  id: 3,
  name: "晨報",
  graph,
  created_ms: 1,
  updated_ms,
  ...extra,
});

afterEach(() => vi.useRealTimers());

describe("useFlowDoc", () => {
  // FR-wf-24
  it("saves shortly after a change and keeps a version after 20 s of stillness", async () => {
    const api = fakeApi({
      "GET /flows/:id": flow(1),
      "PUT /flows/:id": (b: unknown) => flow(2, b as object),
      "POST /flows/:id/versions": { id: 1 },
    });
    const { result } = renderHook(() => useFlowDoc(3));
    await waitFor(() => expect(result.current.graph).not.toBeNull());
    vi.useFakeTimers();
    const moved = { ...graph, nodes: [{ ...graph.nodes[0], x: 50 }] } as never;
    act(() => result.current.edit(moved, { save: false }));
    await act(() => vi.advanceTimersByTimeAsync(SAVE_MS * 2));
    expect(api.called("PUT /flows/:id")).toHaveLength(0);
    act(() => result.current.edit(moved));
    await act(() => vi.advanceTimersByTimeAsync(SAVE_MS + 10));
    expect(api.called("PUT /flows/:id")[0].body).toEqual({
      name: "晨報",
      graph: moved,
    });
    await act(() => vi.advanceTimersByTimeAsync(IDLE_MS));
    expect(api.called("POST /flows/:id/versions")[0].body).toEqual({
      reason: "idle",
    });
    act(() => result.current.rename("早報"));
    await act(() => vi.advanceTimersByTimeAsync(SAVE_MS + 10));
    expect(api.called("PUT /flows/:id")[1].body).toMatchObject({
      name: "早報",
    });
  });

  // FR-wf-11
  it("a change the server refuses is taken back", async () => {
    fakeApi({
      "GET /flows/:id": flow(1),
      "PUT /flows/:id": () =>
        reply(400, { error: "x", code: "flow_line_circle" }),
    });
    const { result } = renderHook(() => useFlowDoc(3));
    await waitFor(() => expect(result.current.graph).not.toBeNull());
    const bad = { ...graph, edges: [{ from: 1, to: 1 }] } as never;
    act(() => result.current.edit(bad));
    expect(result.current.graph?.edges).toHaveLength(1);
    await waitFor(() => expect(result.current.graph?.edges).toHaveLength(0), {
      timeout: 2000,
    });
  });

  // FR-wf-24
  it("leaving the canvas saves what is left and keeps a version", async () => {
    const api = fakeApi({
      "GET /flows/:id": flow(1),
      "PUT /flows/:id": flow(2),
      "POST /flows/:id/versions": { id: 1 },
    });
    const { result, unmount } = renderHook(() => useFlowDoc(3));
    await waitFor(() => expect(result.current.graph).not.toBeNull());
    act(() => result.current.edit({ ...graph, notes: [] } as never));
    unmount();
    await waitFor(() =>
      expect(api.called("POST /flows/:id/versions")[0]?.body).toEqual({
        reason: "closed",
      }),
    );
    expect(api.called("PUT /flows/:id")).toHaveLength(1);
  });
});
