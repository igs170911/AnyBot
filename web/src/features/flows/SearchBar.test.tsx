import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeAll, describe, expect, it, vi } from "vitest";
import type { Graph } from "../../lib/api/flows";
import { SearchBar } from "./SearchBar";

beforeAll(() => {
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
    { id: 1, x: 0, y: 0, type: "prompt", text: "今天的新聞" },
    { id: 2, x: 0, y: 300, type: "prompt", text: "明天的新聞" },
  ],
  edges: [],
  notes: [],
};

describe("SearchBar", () => {
  // FR-wf-1
  it("counts the matches, Enter walks through them and closing clears them", () => {
    const show = vi.fn();
    render(<SearchBar graph={g} bots={[]} show={show} />);
    fireEvent.click(screen.getByRole("button", { name: "搜尋" }));
    const box = screen.getByRole("searchbox");
    fireEvent.change(box, { target: { value: "新聞" } });
    expect(screen.getByText("1/2")).toBeTruthy();
    expect(show).toHaveBeenLastCalledWith(
      expect.objectContaining({ id: 1 }),
      expect.any(Array),
    );
    fireEvent.keyDown(box, { key: "Enter" });
    expect(screen.getByText("2/2")).toBeTruthy();
    expect(show).toHaveBeenLastCalledWith(
      expect.objectContaining({ id: 2 }),
      expect.any(Array),
    );
    fireEvent.keyDown(box, { key: "Enter" });
    expect(screen.getByText("1/2")).toBeTruthy();
    fireEvent.change(box, { target: { value: "不存在" } });
    expect(screen.getByText("沒有符合的")).toBeTruthy();
    expect(show).toHaveBeenLastCalledWith(null, []);
    fireEvent.keyDown(box, { key: "Enter" });
    fireEvent.keyDown(box, { key: "Escape" });
    expect(screen.queryByRole("searchbox")).toBeNull();
    expect(show).toHaveBeenLastCalledWith(null, []);
  });
});
