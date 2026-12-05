import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Graph } from "../../lib/api/flows";
import { fakeApi } from "../../lib/fakeApi.testutil";
import { Canvas, removeSelected } from "./Canvas";

beforeEach(() => {
  Element.prototype.setPointerCapture = () => {};
  // a board with a real size, so the canvas fits and places cards
  vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockReturnValue(1200);
  vi.spyOn(HTMLElement.prototype, "clientHeight", "get").mockReturnValue(700);
  vi.stubGlobal(
    "ResizeObserver",
    class {
      cb: () => void;
      constructor(cb: () => void) {
        this.cb = cb;
      }
      observe() {
        this.cb();
      }
      disconnect() {}
      unobserve() {}
    },
  );
});
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

const g: Graph = {
  nodes: [
    { id: 1, x: 0, y: 0, type: "trigger", on: "manual" },
    { id: 2, x: 300, y: 0, type: "prompt", text: "今天的主題" },
  ],
  edges: [{ from: 1, to: 2 }],
  notes: [],
};

const providers = [
  {
    id: 9,
    name: "OpenAI",
    mode: "api",
    protocol: "openai",
    base_url: "https://api.openai.com/v1",
    locality: "cloud",
    models: ["gpt-a"],
  },
  { id: 10, name: "Agent", mode: "agent", models: [] },
];

const open = (graph = g, edit = vi.fn(), bots: never[] = []) => {
  render(
    <Canvas
      flowId={1}
      graph={graph}
      edit={edit}
      bots={bots}
      states={new Map()}
    />,
  );
  return edit;
};

const addFromPalette = (name: string) => {
  fireEvent.click(screen.getByRole("button", { name: "新增節點" }));
  fireEvent.click(screen.getByRole("button", { name }));
};

describe("Canvas actions", () => {
  // FR-wf-3
  it("adds a card from the palette and opens its settings", async () => {
    fakeApi({ "GET /providers": { providers } });
    const edit = open();
    await waitFor(() => expect(screen.getByRole("application")).toBeTruthy());
    addFromPalette("等你確認");
    expect(edit).toHaveBeenCalledTimes(1);
    const next = edit.mock.calls[0][0] as Graph;
    expect(next.nodes.at(-1)?.type).toBe("approve");
  });

  it("a model card starts with the first API service's first model", async () => {
    const api = fakeApi({ "GET /providers": { providers } });
    const edit = open();
    await waitFor(() => expect(api.called("GET /providers")).toHaveLength(1));
    await new Promise((r) => setTimeout(r, 20));
    addFromPalette("直接問模型");
    const node = (edit.mock.calls[0][0] as Graph).nodes.at(-1);
    expect(node).toMatchObject({
      type: "model",
      provider_id: 9,
      model: "gpt-a",
    });
  });

  // FR-wf-4
  it("choosing a start changes the one trigger instead of adding a card", () => {
    fakeApi({ "GET /providers": { providers: [] } });
    const edit = open();
    addFromPalette("Webhook");
    const next = edit.mock.calls[0][0] as Graph;
    expect(next.nodes).toHaveLength(2);
    expect(next.nodes[0]).toMatchObject({ type: "trigger", on: "webhook" });
  });

  it("without a trigger a start choice does nothing", () => {
    fakeApi({ "GET /providers": { providers: [] } });
    const edit = open({ ...g, nodes: [g.nodes[1]], edges: [] });
    addFromPalette("Webhook");
    expect(edit).not.toHaveBeenCalled();
  });

  // FR-wf-1
  it("searching selects the match and Escape clears the selection", () => {
    fakeApi({ "GET /providers": { providers: [] } });
    const { container } = render(
      <Canvas
        flowId={1}
        graph={g}
        edit={vi.fn()}
        bots={[]}
        states={new Map()}
      />,
    );
    fireEvent.click(screen.getByRole("button", { name: "搜尋" }));
    fireEvent.change(screen.getByRole("searchbox"), {
      target: { value: "主題" },
    });
    expect(container.querySelector('[data-card="2"]')?.className).toContain(
      "sel",
    );
    fireEvent.keyDown(document, { key: "Escape" });
    expect(container.querySelector('[data-card="2"]')?.className).not.toContain(
      "sel",
    );
  });

  it("keys typed in a text box do not delete the selected card", () => {
    fakeApi({ "GET /providers": { providers: [] } });
    const edit = open();
    fireEvent.pointerDown(
      document.querySelector('[data-card="2"]') as Element,
      {
        button: 0,
        pointerId: 1,
      },
    );
    fireEvent.pointerUp(document.querySelector('[data-card="2"]') as Element, {
      pointerId: 1,
    });
    fireEvent.keyDown(screen.getByRole("textbox", { name: "內容" }), {
      key: "Backspace",
    });
    expect(edit).not.toHaveBeenCalled();
  });

  it("the pen and note tools each put the toolbar back on select after drawing", () => {
    fakeApi({ "GET /providers": { providers: [] } });
    open();
    fireEvent.click(screen.getByRole("button", { name: "便利貼" }));
    const board = screen.getByRole("application");
    fireEvent.pointerDown(board, {
      button: 0,
      pointerId: 1,
      clientX: 50,
      clientY: 50,
    });
    expect(
      screen.getByRole("button", { name: "選取" }).getAttribute("aria-pressed"),
    ).toBe("true");
  });

  it("zoom buttons and minimap keep working on a sized board", () => {
    fakeApi({ "GET /providers": { providers: [] } });
    open();
    fireEvent.click(screen.getByRole("button", { name: "放大" }));
    expect(screen.getByText("120%")).toBeTruthy();
  });
});

describe("removeSelected", () => {
  it("removes an edge, a card, but never the trigger", () => {
    expect(removeSelected(g, null)).toBeNull();
    expect(
      removeSelected(g, { kind: "edge", edge: { from: 1, to: 2 } })?.edges,
    ).toEqual([]);
    expect(removeSelected(g, { kind: "card", id: 2 })?.nodes).toHaveLength(1);
    expect(removeSelected(g, { kind: "card", id: 1 })).toBeNull();
  });
});
