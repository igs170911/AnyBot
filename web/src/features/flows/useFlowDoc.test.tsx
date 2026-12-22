import { act, renderHook, waitFor } from "@testing-library/react";
import fc from "fast-check";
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

type Put = { name: string; graph: { nodes: { x: number }[] } };

/** A server with several workflows whose saves (and reads) end only when the test says so. */
function slowServer() {
  const held: (() => void)[] = [];
  const reads = new Map<string, Promise<unknown>>();
  let ms = 100;
  const api = fakeApi({
    "GET /flows/:id": async (_b: unknown, p: Record<string, string>) => {
      await reads.get(p.id);
      return flow(p.id === "1" ? 100 : 50, { id: +p.id, name: `F${p.id}` });
    },
    "PUT /flows/:id": async (b: unknown, p: Record<string, string>) => {
      await new Promise<void>((ok) => held.push(ok));
      return flow(++ms, { id: +p.id, ...(b as object) });
    },
    "POST /flows/:id/versions": { id: 1 },
  });
  const puts = (id: number) =>
    api
      .called("PUT /flows/:id")
      .filter((c) => c.path === `/flows/${id}`)
      .map((c) => c.body as Put);
  const finish = () => act(async () => held.shift()?.());
  return { api, puts, finish, reads };
}
const at = (x: number) =>
  ({ ...graph, nodes: [{ ...graph.nodes[0], x }] }) as never;
const wait = (ms: number) => act(() => vi.advanceTimersByTimeAsync(ms));

describe("useFlowDoc between two workflows", () => {
  it("a late answer for the one just left never lands on the one shown", async () => {
    vi.useFakeTimers();
    const { puts, finish, reads } = slowServer();
    let arrive = () => {};
    reads.set("1", new Promise<void>((ok) => (arrive = ok)));
    const { result, rerender } = renderHook(({ id }) => useFlowDoc(id), {
      initialProps: { id: 1 },
    });
    rerender({ id: 2 });
    await wait(1);
    expect(result.current.flow?.name).toBe("F2");
    await act(async () => arrive());
    await wait(1);
    expect(result.current.flow?.name).toBe("F2");
    act(() => result.current.edit(at(9)));
    await wait(SAVE_MS + 10);
    expect(puts(2)).toHaveLength(1);
    expect(puts(2)[0].name).toBe("F2");
    await finish();
  });

  it("switching while a save is on its way shows the new one, and the old one's save ends in order", async () => {
    vi.useFakeTimers();
    const { puts, finish } = slowServer();
    const { result, rerender } = renderHook(({ id }) => useFlowDoc(id), {
      initialProps: { id: 1 },
    });
    await wait(1);
    act(() => result.current.edit(at(5)));
    await wait(SAVE_MS + 10);
    act(() => result.current.edit(at(6)));
    rerender({ id: 2 });
    await wait(1);
    expect(result.current.flow?.name).toBe("F2");
    expect(result.current.graph).not.toBeNull();
    expect(puts(1).map((p) => p.graph.nodes[0].x)).toEqual([5]);
    await finish();
    await wait(1);
    expect(puts(1).map((p) => p.graph.nodes[0].x)).toEqual([5, 6]);
    await finish();
    expect(result.current.flow?.name).toBe("F2");
  });

  it("flush waits for the save already on its way, so a run uses the picture shown", async () => {
    vi.useFakeTimers();
    const { puts, finish } = slowServer();
    const { result } = renderHook(() => useFlowDoc(1));
    await wait(1);
    act(() => result.current.edit(at(5)));
    await wait(SAVE_MS + 10);
    act(() => result.current.edit(at(6)));
    let done = false;
    result.current.flush().then(() => {
      done = true;
    });
    await finish();
    expect(done).toBe(false);
    await finish();
    await wait(1);
    expect(done).toBe(true);
    expect(puts(1).at(-1)?.graph.nodes[0].x).toBe(6);
  });

  it("whatever order moves, renames and slow saves come in, the last picture and the last name are saved", async () => {
    const step = fc.oneof(
      fc.record({ x: fc.integer({ min: 1, max: 99 }) }),
      fc.record({ name: fc.constantFrom("甲", "乙", "丙") }),
      fc.constant("wait" as const),
      fc.constant("finish" as const),
    );
    await fc.assert(
      fc.asyncProperty(
        fc.array(step, { minLength: 2, maxLength: 10 }),
        async (steps) => {
          vi.useFakeTimers();
          const { puts, finish } = slowServer();
          const { result, unmount } = renderHook(() => useFlowDoc(1));
          await wait(1);
          let x = 0;
          let name = "F1";
          for (const s of steps) {
            if (s === "wait") await wait(SAVE_MS + 10);
            else if (s === "finish") await finish();
            else if ("x" in s) {
              x = s.x;
              act(() => result.current.edit(at(x)));
            } else {
              name = s.name;
              act(() => result.current.rename(name));
            }
          }
          for (let i = 0; i < steps.length + 1; i++) {
            await wait(SAVE_MS + 10);
            await finish();
          }
          const last = puts(1).at(-1);
          if (last) {
            expect(last.graph.nodes[0].x).toBe(x);
            expect(last.name).toBe(name);
          }
          expect(result.current.graph?.nodes[0].x).toBe(x);
          expect(result.current.flow?.name).toBe(name);
          unmount();
        },
      ),
      { numRuns: 40 },
    );
  });
});
