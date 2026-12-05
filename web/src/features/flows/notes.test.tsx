import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeAll, describe, expect, it, vi } from "vitest";
import type { Graph } from "../../lib/api/flows";
import { Canvas } from "./Canvas";
import { noteColor, penNote, placeNote, shapeNote } from "./noteDraw";
import { findAll } from "./search";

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
    { id: 2, x: 300, y: 0, type: "prompt", text: "週末的主題" },
  ],
  edges: [],
  notes: [],
};

describe("notes and search", () => {
  // FR-wf-14
  it("puts down sticky notes, words, shapes and pen strokes with their colours", () => {
    const s = placeNote(g, "sticky", { x: 100, y: 100 }, "你");
    expect(s.graph.notes[0]).toMatchObject({
      kind: "sticky",
      x: 0,
      y: 45,
      color: "yellow",
      author: "你",
    });
    expect(
      placeNote(g, "text", { x: 0, y: 0 }, "你").graph.notes[0],
    ).toMatchObject({ kind: "text", author: "", color: "ink" });
    expect(
      shapeNote(g, { x: 50, y: 50 }, { x: 10, y: 0 }).graph.notes[0],
    ).toMatchObject({ x: 10, y: 0, w: 40, h: 50 });
    expect(
      shapeNote(g, { x: 5, y: 5 }, { x: 6, y: 6 }).graph.notes[0],
    ).toMatchObject({ w: 160, h: 100 });
    const pen = penNote(g, [
      { x: 10, y: 20 },
      { x: 30, y: 5 },
    ]);
    expect(pen?.graph.notes[0]).toMatchObject({
      x: 10,
      y: 5,
      w: 20,
      h: 15,
      points: [
        [0, 15],
        [20, 0],
      ],
    });
    expect(penNote(g, [{ x: 1, y: 1 }])).toBeNull();
    expect(noteColor({ kind: "sticky", color: "green" })).toBe(
      "var(--note-green)",
    );
    expect(noteColor({ kind: "sticky", color: "x" })).toBe(
      "var(--note-yellow)",
    );
    expect(noteColor({ kind: "pen", color: "purple" })).toBe("var(--purple)");
    expect(noteColor({ kind: "shape", color: "" })).toBe("var(--ink)");
  });

  // FR-wf-1
  it("finds words of cards and notes, top to bottom", () => {
    const withNote = placeNote(g, "sticky", { x: 100, y: 500 }, "你").graph;
    withNote.notes[0].text = "週末改成 10 點？";
    expect(findAll(withNote, "週末", []).map((m) => m.id)).toEqual([2, 3]);
    expect(findAll(withNote, "  ", [])).toEqual([]);
  });

  // FR-wf-14
  it("the sticky tool puts a note down to write in; a note's colour changes from the panel", () => {
    let graph = g;
    const edit = vi.fn((next: Graph) => {
      graph = next;
    });
    const { container, rerender } = render(
      <Canvas
        flowId={1}
        graph={graph}
        edit={edit}
        bots={[]}
        states={new Map()}
      />,
    );
    fireEvent.click(screen.getByRole("button", { name: "便利貼" }));
    const board = container.querySelector(".fl-board") as HTMLElement;
    fireEvent.pointerDown(board, {
      button: 0,
      pointerId: 1,
      clientX: 200,
      clientY: 200,
    });
    expect(graph.notes).toHaveLength(1);
    rerender(
      <Canvas
        flowId={1}
        graph={graph}
        edit={edit}
        bots={[]}
        states={new Map()}
      />,
    );
    const box = screen.getAllByRole("textbox", { name: "文字" })[0];
    fireEvent.change(box, { target: { value: "記得週末改時間" } });
    expect(graph.notes[0].text).toBe("記得週末改時間");
    rerender(
      <Canvas
        flowId={1}
        graph={graph}
        edit={edit}
        bots={[]}
        states={new Map()}
      />,
    );
    fireEvent.click(screen.getByRole("radio", { name: "綠" }));
    expect(graph.notes[0].color).toBe("green");
    expect(screen.getByText("— 你")).toBeTruthy();
    expect(
      screen.getByRole("button", { name: "選取" }).getAttribute("aria-pressed"),
    ).toBe("true");
  });
});
