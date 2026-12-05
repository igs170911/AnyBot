import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { Graph } from "../../lib/api/flows";
import { Side } from "./Side";

afterEach(cleanup);

const g: Graph = {
  nodes: [{ id: 1, x: 0, y: 0, type: "prompt", text: "a" }],
  edges: [],
  notes: [
    {
      id: 7,
      kind: "sticky",
      x: 0,
      y: 0,
      w: 100,
      h: 100,
      text: "n",
      color: "yellow",
      author: "",
      points: [],
    },
  ],
};

const view = (sel: Parameters<typeof Side>[0]["sel"]) => {
  const p = { edit: vi.fn(), select: vi.fn() };
  const r = render(
    <Side
      flowId={1}
      graph={g}
      edit={p.edit}
      sel={sel}
      select={p.select}
      bots={[]}
      providers={[]}
    />,
  );
  return { ...p, ...r };
};

describe("Side", () => {
  it("shows nothing when nothing, or something already gone, is selected", () => {
    expect(view(null).container.innerHTML).toBe("");
    cleanup();
    expect(view({ kind: "card", id: 99 }).container.innerHTML).toBe("");
    cleanup();
    expect(view({ kind: "note", id: 99 }).container.innerHTML).toBe("");
  });

  it("a card: edits, duplicates (and selects the copy), removes and closes", () => {
    const p = view({ kind: "card", id: 1 });
    fireEvent.change(screen.getByRole("textbox", { name: "內容" }), {
      target: { value: "b" },
    });
    expect(p.edit).toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "複製" }));
    expect(p.select).toHaveBeenLastCalledWith({
      kind: "card",
      id: expect.any(Number),
    });
    fireEvent.click(screen.getByRole("button", { name: "刪除" }));
    expect(p.select).toHaveBeenLastCalledWith(null);
    fireEvent.click(screen.getByRole("button", { name: "關閉設定" }));
    expect(p.select).toHaveBeenLastCalledWith(null);
  });

  it("a note: picks its colour, edits its words and removes it", () => {
    const p = view({ kind: "note", id: 7 });
    fireEvent.click(screen.getAllByRole("radio")[0]);
    fireEvent.change(screen.getByRole("textbox", { name: /./ }), {
      target: { value: "new" },
    });
    expect(p.edit).toHaveBeenCalledTimes(2);
    fireEvent.click(screen.getByRole("button", { name: "刪除" }));
    expect(p.edit).toHaveBeenCalledTimes(3);
    fireEvent.click(screen.getByRole("button", { name: "關閉設定" }));
    expect(p.select).toHaveBeenLastCalledWith(null);
  });
});
