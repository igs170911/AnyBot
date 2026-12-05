import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeAll, describe, expect, it, vi } from "vitest";
import type { Graph } from "../../lib/api/flows";
import { Canvas } from "./Canvas";

beforeAll(() => {
  Element.prototype.setPointerCapture = () => {};
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe() {}
      disconnect() {}
      unobserve() {}
    },
  );
});
afterEach(cleanup);

const g: Graph = {
  nodes: [
    { id: 1, x: 0, y: 0, type: "trigger", on: "manual" },
    { id: 2, x: 300, y: 0, type: "prompt", text: "今天的主題" },
    { id: 3, x: 300, y: 200, type: "approve", prompt: "要寄出嗎？" },
  ],
  edges: [{ from: 1, to: 2 }],
  notes: [],
};

describe("Canvas", () => {
  // FR-wf-13, FR-wf-1
  it("fades a card the trigger does not reach, zooms with the bar, and Delete removes the selected card", () => {
    const edit = vi.fn();
    const { container } = render(
      <Canvas
        flowId={1}
        graph={g}
        edit={edit}
        bots={[]}
        states={new Map([[2, "done"]])}
      />,
    );
    const card = (id: number) =>
      container.querySelector(`[data-card="${id}"]`) as HTMLElement;
    expect(card(3).className).toContain("faded");
    expect(card(2).className).not.toContain("faded");
    expect(screen.getByText("完成")).toBeTruthy();
    expect(screen.getByText("100%")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "放大" }));
    expect(screen.getByText("120%")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "縮小" }));
    fireEvent.click(screen.getByRole("button", { name: "符合畫面" }));
    fireEvent.pointerDown(card(3), { button: 0, pointerId: 1 });
    fireEvent.pointerUp(card(3), { button: 0, pointerId: 1 });
    expect(card(3).className).toContain("sel");
    fireEvent.keyDown(document, { key: "Delete" });
    expect(edit).toHaveBeenCalledWith(
      expect.objectContaining({ nodes: g.nodes.slice(0, 2) }),
    );
    fireEvent.click(screen.getByRole("button", { name: "拖曳" }));
    expect(
      screen.getByRole("button", { name: "拖曳" }).getAttribute("aria-pressed"),
    ).toBe("true");
  });

  // FR-wf-22: what a Bot just changed is lit
  it("lights the cards and notes a Bot just changed", () => {
    const withNote: Graph = {
      ...g,
      notes: [
        {
          id: 4,
          kind: "sticky",
          x: 0,
          y: 200,
          w: 200,
          h: 110,
          text: "嗨",
          color: "yellow",
          author: "寫作夥伴",
          points: [],
        },
      ],
    };
    const { container } = render(
      <Canvas
        flowId={1}
        graph={withNote}
        edit={vi.fn()}
        bots={[]}
        states={new Map()}
        lit={new Set([2, 4])}
      />,
    );
    expect(container.querySelector('[data-card="2"]')?.className).toContain(
      "lit",
    );
    expect(container.querySelector('[data-card="3"]')?.className).not.toContain(
      "lit",
    );
    expect(container.querySelector(".fl-note.lit")).toBeTruthy();
    expect(screen.getByText("— 寫作夥伴")).toBeTruthy();
  });
});
