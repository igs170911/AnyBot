import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeAll, describe, expect, it, vi } from "vitest";
import { Markdown } from "../Markdown";
import { parseOutline } from "./MindMap";
import { FakeResizeObserver, fireResize } from "./testRo.testutil";

type Filter = (e: Partial<MouseEvent>) => boolean;
const mm = vi.hoisted(() => ({
  filter: undefined as unknown,
  opts: undefined as unknown,
  zoom: { filter: vi.fn() },
  setOptions: vi.fn(),
  setData: vi.fn(() => Promise.resolve()),
  fit: vi.fn(() => Promise.resolve()),
  rescale: vi.fn(() => Promise.resolve()),
  destroy: vi.fn(),
}));
vi.mock("markmap-view", () => ({
  Markmap: {
    create: (_svg: SVGElement, opts: unknown) => {
      mm.opts = opts;
      return mm;
    },
  },
}));

beforeAll(() => {
  vi.stubGlobal("ResizeObserver", FakeResizeObserver);
});

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});

function text(html: string): string {
  const d = document.createElement("div");
  d.innerHTML = html;
  return d.textContent ?? "";
}

const outline = "```markmap\n# 計畫\n## 基礎\n- 語法\n## 進階\n```";

describe("mind map", () => {
  // FR-chat-27
  it("draws_the_outline_with_branch_colours_and_fits", async () => {
    const { container } = render(<Markdown text={outline} />);
    await waitFor(() => expect(mm.setData).toHaveBeenCalled());
    const root = (mm.setData.mock.calls[0] as unknown[])[0] as {
      content: string;
      children: { content: string }[];
    };
    expect(text(root.content)).toBe("計畫");
    expect(root.children.map((c) => text(c.content))).toEqual(["基礎", "進階"]);
    await waitFor(() => expect(mm.fit).toHaveBeenCalled());
    expect(screen.getByRole("figure", { name: "心智圖" })).toBeTruthy();
    expect(container.querySelector("svg.markmap")).not.toBeNull();
    const { color } = (mm.setOptions.mock.calls[0] as unknown[])[0] as {
      color: (n: unknown) => string;
    };
    expect(typeof color({ state: { path: "1.2.3" } })).toBe("string");
    expect(typeof color({})).toBe("string");
    const { lineWidth } = mm.opts as { lineWidth: (n: unknown) => number };
    expect(lineWidth({ state: { depth: 0 } })).toBe(4);
    expect(lineWidth({ state: { depth: 5 } })).toBe(1.5);
    expect(lineWidth({})).toBe(4);
  });

  it("zooms_fits_and_goes_full_screen_from_the_bar", async () => {
    const { container } = render(<Markdown text={outline} />);
    await waitFor(() => expect(mm.setData).toHaveBeenCalled());
    fireEvent.click(screen.getByRole("button", { name: "放大" }));
    expect(mm.rescale).toHaveBeenLastCalledWith(1.25);
    fireEvent.click(screen.getByRole("button", { name: "縮小" }));
    expect(mm.rescale).toHaveBeenLastCalledWith(0.8);
    mm.fit.mockClear();
    fireEvent.click(screen.getByRole("button", { name: "整張看" }));
    expect(mm.fit).toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "全螢幕" }));
    expect(container.querySelector(".md-diagram.full")).not.toBeNull();
    const filter = mm.zoom.filter.mock.calls[0]?.[0] as Filter;
    expect(filter({ type: "wheel", ctrlKey: false })).toBe(true);
    fireEvent.keyDown(window, { key: "Escape" });
    expect(container.querySelector(".md-diagram.full")).toBeNull();
    expect(filter({ type: "wheel", ctrlKey: false })).toBe(false);
    expect(filter({ type: "wheel", ctrlKey: true })).toBe(true);
    expect(filter({ type: "mousedown", ctrlKey: false, button: 0 })).toBe(true);
    expect(filter({ type: "mousedown", ctrlKey: false, button: 2 })).toBe(
      false,
    );
    fireEvent.click(screen.getByRole("button", { name: "全螢幕" }));
    fireEvent.click(screen.getByRole("button", { name: "離開全螢幕" }));
    expect(container.querySelector(".md-diagram.full")).toBeNull();
  });

  it("refits_when_resized_and_shows_source_and_copy", async () => {
    const { container } = render(<Markdown text={outline} />);
    await waitFor(() => expect(mm.setData).toHaveBeenCalled());
    const svg = container.querySelector("svg.markmap") as SVGElement;
    Object.defineProperty(svg, "clientWidth", { value: 300 });
    mm.fit.mockClear();
    act(() => fireResize());
    expect(mm.fit).toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "看原始碼" }));
    expect(container.querySelector(".md-code")?.textContent).toContain(
      "## 基礎",
    );
    expect(screen.queryByRole("button", { name: "放大" })).toBeNull();
    expect(
      screen.getAllByRole("button", { name: "複製" }).length,
    ).toBeGreaterThan(0);
    fireEvent.click(screen.getByRole("button", { name: "看圖" }));
    expect(
      container.querySelector(".md-diagram-canvas")?.hasAttribute("hidden"),
    ).toBe(false);
    cleanup();
    expect(mm.destroy).toHaveBeenCalled();
  });

  it("turns_a_mermaid_mindmap_into_the_same_outline", async () => {
    render(
      <Markdown text={"```mermaid\nmindmap\n  root((根))\n    枝\n```"} />,
    );
    await waitFor(() => expect(mm.setData).toHaveBeenCalled());
    const root = (mm.setData.mock.calls[0] as unknown[])[0] as {
      content: string;
      children: { content: string }[];
    };
    expect(text(root.content)).toBe("根");
    expect(text(root.children[0]?.content ?? "")).toBe("枝");
  });

  it("shows_html_as_text_and_refuses_an_empty_outline", () => {
    const parsed = parseOutline("# <img src=x onerror=alert(1)>");
    expect("root" in parsed && parsed.root.content).toContain("&lt;img");
    expect(parseOutline("")).toEqual({ error: "empty" });
  });

  it("falls_back_to_the_source_when_empty", async () => {
    render(<Markdown text={"```markmap\n\n```"} />);
    await waitFor(() =>
      expect(screen.getByText("圖畫不出來：empty")).toBeTruthy(),
    );
  });
});
