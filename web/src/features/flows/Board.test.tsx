import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeAll, describe, expect, it, vi } from "vitest";
import type { Graph } from "../../lib/api/flows";
import { Board, type Tool } from "./Board";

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
    { id: 2, x: 300, y: 0, type: "prompt", text: "主題" },
  ],
  edges: [],
  notes: [
    {
      id: 5,
      kind: "sticky",
      x: 0,
      y: 300,
      w: 200,
      h: 110,
      text: "嗨",
      color: "yellow",
      author: "我",
      points: [],
    },
  ],
};

function setup(tool: Tool = "select") {
  const p = {
    edit: vi.fn(),
    setView: vi.fn(),
    setSize: vi.fn(),
    select: vi.fn(),
    notes: {
      author: "我",
      editing: null,
      setEditing: vi.fn(),
      setText: vi.fn(),
      drawn: vi.fn(),
    },
  };
  const { container } = render(
    <Board
      graph={g}
      edit={p.edit}
      bots={[]}
      view={{ x: 0, y: 0, z: 1 }}
      setView={p.setView}
      setSize={p.setSize}
      sel={null}
      select={p.select}
      tool={tool}
      states={new Map()}
      notes={p.notes}
    />,
  );
  const board = screen.getByRole("application");
  const card = (id: number) =>
    container.querySelector(`[data-card="${id}"]`) as HTMLElement;
  return { p, board, card, container };
}

const at = (x: number, y: number) => ({
  button: 0,
  pointerId: 1,
  clientX: x,
  clientY: y,
});

describe("Board", () => {
  it("ignores other mouse buttons and pans on the empty board", () => {
    const { p, board } = setup();
    fireEvent.pointerDown(board, { ...at(5, 5), button: 2 });
    expect(p.select).not.toHaveBeenCalled();
    fireEvent.pointerDown(board, at(5, 5));
    expect(p.select).toHaveBeenCalledWith(null);
    fireEvent.pointerMove(board, at(25, 15));
    expect(p.setView).toHaveBeenCalled();
    fireEvent.pointerUp(board, at(25, 15));
    expect(board.className).not.toContain("panning");
  });

  it("dragging a card moves it live and saves on release", () => {
    const { p, board, card } = setup();
    fireEvent.pointerDown(card(2), at(310, 10));
    expect(p.select).toHaveBeenCalledWith({ kind: "card", id: 2 });
    fireEvent.pointerMove(board, at(360, 60));
    expect(p.edit).toHaveBeenCalledWith(expect.anything(), { save: false });
    fireEvent.pointerUp(board, at(360, 60));
    expect(p.edit).toHaveBeenCalledTimes(2);
  });

  it("wheel pans, and Ctrl+wheel zooms; wheel in a text area is left alone", () => {
    const { p, board } = setup();
    fireEvent.wheel(board, { deltaX: 3, deltaY: 4 });
    fireEvent.wheel(board, { deltaY: -100, ctrlKey: true });
    expect(p.setView).toHaveBeenCalledTimes(2);
    const fn = p.setView.mock.calls[0][0] as (v: unknown) => unknown;
    expect(fn({ x: 10, y: 10, z: 1 })).toEqual({ x: 7, y: 6, z: 1 });
    const ta = document.createElement("textarea");
    board.append(ta);
    fireEvent.wheel(ta, { deltaY: 5 });
    expect(p.setView).toHaveBeenCalledTimes(2);
  });

  it("the sticky tool puts a note down and starts writing in it", () => {
    const { p, board } = setup("sticky");
    fireEvent.pointerDown(board, at(40, 40));
    expect(p.edit).toHaveBeenCalled();
    expect(p.notes.setEditing).toHaveBeenCalled();
    expect(p.notes.drawn).toHaveBeenCalled();
  });

  it("the pen draws a stroke and the shape tool a box, each becoming a selected note", () => {
    const pen = setup("pen");
    fireEvent.pointerDown(pen.board, at(10, 10));
    fireEvent.pointerMove(pen.board, at(40, 30));
    fireEvent.pointerMove(pen.board, at(80, 60));
    expect(document.querySelector("polyline")).toBeTruthy();
    fireEvent.pointerUp(pen.board, at(80, 60));
    expect(pen.p.select).toHaveBeenLastCalledWith(
      expect.objectContaining({ kind: "note" }),
    );
    expect(pen.p.notes.drawn).toHaveBeenCalled();
    cleanup();
    const sh = setup("shape");
    fireEvent.pointerDown(sh.board, at(10, 10));
    fireEvent.pointerMove(sh.board, at(110, 90));
    expect(document.querySelector(".fl-note.shape")).toBeTruthy();
    fireEvent.pointerUp(sh.board, at(110, 90));
    expect(sh.p.edit).toHaveBeenCalled();
    expect(sh.p.notes.drawn).toHaveBeenCalled();
  });

  it("the hand tool pans even over a card, and cancel ends a gesture", () => {
    const { p, board, card } = setup("hand");
    fireEvent.pointerDown(card(1), at(5, 5));
    expect(board.className).toContain("panning");
    fireEvent.pointerCancel(board);
    expect(board.className).not.toContain("panning");
    fireEvent.pointerMove(board, at(9, 9));
    expect(p.setView).not.toHaveBeenCalled();
  });

  it("double-clicking a sticky note edits it; a card does not", () => {
    const { p, board, container } = setup();
    fireEvent.doubleClick(
      container.querySelector('[data-card="1"]') as Element,
    );
    expect(p.notes.setEditing).not.toHaveBeenCalled();
    fireEvent.doubleClick(
      container.querySelector('[data-note="5"]') as Element,
    );
    expect(p.notes.setEditing).toHaveBeenCalledWith(5);
    fireEvent.pointerUp(board, at(0, 0));
  });
});
