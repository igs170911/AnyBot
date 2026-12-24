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
import { FakeResizeObserver } from "./testRo.testutil";

const mermaid = vi.hoisted(() => ({
  initialize: vi.fn(),
  render: vi.fn(() => Promise.resolve({ svg: '<svg data-m="1"></svg>' })),
}));
vi.mock("mermaid", () => ({ default: mermaid }));

const rf = vi.hoisted(() => ({
  zoomIn: vi.fn(),
  zoomOut: vi.fn(),
  fitView: vi.fn(),
}));
vi.mock("@xyflow/react", async (real) => {
  const mod = await real<typeof import("@xyflow/react")>();
  return {
    ...mod,
    useReactFlow: () => rf,
    ReactFlow: (props: Parameters<typeof mod.ReactFlow>[0]) => (
      <mod.ReactFlow {...props} onInit={() => props.onInit?.(rf as never)} />
    ),
  };
});

beforeAll(() => {
  vi.stubGlobal("ResizeObserver", FakeResizeObserver);
});

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});

const flow =
  "```mermaid\ngraph TD\n  A[提問] -->|想| B{選語言}\n  B --> C(Python)\n```";

describe("flowchart", () => {
  // FR-chat-27
  it("draws_nodes_with_their_shapes_and_no_map_over_a_small_one", async () => {
    const { container } = render(<Markdown text={flow} />);
    await waitFor(() =>
      expect(container.querySelectorAll(".flow-node")).toHaveLength(3),
    );
    expect(
      container.querySelector(".flow-node.diamond polygon"),
    ).not.toBeNull();
    expect(container.querySelector(".flow-node.round")?.textContent).toBe(
      "Python",
    );
    expect(container.querySelector(".react-flow__minimap")).toBeNull();
    expect(screen.getByRole("figure", { name: "流程圖" })).toBeTruthy();
    expect(mermaid.render).not.toHaveBeenCalled();
  });

  it("gives_a_big_chart_a_small_map", async () => {
    const chain = Array.from({ length: 14 }, (_, i) => `N${i} --> N${i + 1}`);
    const { container } = render(
      <Markdown
        text={`\`\`\`mermaid\ngraph TD\n${chain.join("\n")}\n\`\`\``}
      />,
    );
    await waitFor(() =>
      expect(container.querySelector(".react-flow__minimap")).not.toBeNull(),
    );
  });

  it("zooms_and_fits_from_the_bar_and_refits_in_full_screen", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    try {
      const { container } = render(<Markdown text={flow} />);
      await waitFor(() =>
        expect(container.querySelectorAll(".flow-node")).toHaveLength(3),
      );
      fireEvent.click(screen.getByRole("button", { name: "放大" }));
      expect(rf.zoomIn).toHaveBeenCalled();
      fireEvent.click(screen.getByRole("button", { name: "縮小" }));
      expect(rf.zoomOut).toHaveBeenCalled();
      rf.fitView.mockClear();
      fireEvent.click(screen.getByRole("button", { name: "整張看" }));
      expect(rf.fitView).toHaveBeenCalledTimes(1);
      fireEvent.click(screen.getByRole("button", { name: "全螢幕" }));
      act(() => {
        vi.advanceTimersByTime(100);
      });
      expect(rf.fitView).toHaveBeenLastCalledWith(
        expect.objectContaining({ maxZoom: 2 }),
      );
    } finally {
      vi.useRealTimers();
    }
  });

  it("leaves_what_it_cannot_parse_to_mermaid", async () => {
    const { container } = render(
      <Markdown text={"```mermaid\ngraph TD\nsubgraph 一\nA-->B\nend\n```"} />,
    );
    await waitFor(() =>
      expect(container.querySelector("svg[data-m]")).not.toBeNull(),
    );
    expect(container.querySelector(".flow-node")).toBeNull();
  });
});
