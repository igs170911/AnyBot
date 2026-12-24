import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeAll, describe, expect, it, vi } from "vitest";
import { t } from "../../i18n";
import { NodePalette, paletteMatch, paletteName } from "./NodePalette";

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

describe("新增節點", () => {
  // FR-wf-3
  it("has four groups, finds by name or group, and adds what is picked", () => {
    const name = paletteName;
    const group = (g: string) => t(`flows.group.${g}` as "flows.group.flow");
    expect(paletteMatch("", name, group).map((g) => g.id)).toEqual([
      "trigger",
      "input",
      "step",
      "flow",
    ]);
    const kinds = (q: string) =>
      paletteMatch(q, name, group).flatMap((g) => g.items.map((i) => i.kind));
    expect(kinds("條件")).toEqual(["check"]);
    expect(kinds("步驟")).toEqual(["bot", "model"]);
    // FR-wf-4: the trigger group lists the kinds of start
    expect(paletteMatch("觸發", name, group)[0].items.map((i) => i.on)).toEqual(
      ["manual", "schedule", "watch", "webhook"],
    );
    expect(paletteMatch("xyz", name, group)).toEqual([]);
    const add = vi.fn();
    render(<NodePalette add={add} />);
    fireEvent.click(screen.getByRole("button", { name: "新增節點" }));
    expect(screen.getByRole("dialog", { name: "新增節點" })).toBeTruthy();
    expect(screen.getByText("輸入")).toBeTruthy();
    fireEvent.change(screen.getByRole("searchbox", { name: "找節點" }), {
      target: { value: "Bot" },
    });
    fireEvent.keyDown(screen.getByRole("searchbox", { name: "找節點" }), {
      key: "Enter",
    });
    expect(add).toHaveBeenCalledWith("bot", undefined);
    expect(screen.queryByRole("dialog", { name: "新增節點" })).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "新增節點" }));
    fireEvent.click(screen.getByRole("button", { name: "等你確認" }));
    expect(add).toHaveBeenLastCalledWith("approve", undefined);
    fireEvent.click(screen.getByRole("button", { name: "新增節點" }));
    fireEvent.click(screen.getByRole("button", { name: "Webhook" }));
    expect(add).toHaveBeenLastCalledWith("trigger", "webhook");
  });
});
