import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { Markdown } from "./Markdown";

const mermaid = vi.hoisted(() => ({
  initialize: vi.fn(),
  render: vi.fn(),
}));
vi.mock("mermaid", () => ({ default: mermaid }));

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
});

const diagram = "```mermaid\nsequenceDiagram\n  A->>B: hi\n```";

describe("mermaid", () => {
  // FR-chat-27
  it("draws_with_strict_security_and_toggles_to_source", async () => {
    mermaid.render.mockResolvedValue({ svg: '<svg data-x="1"></svg>' });
    const { container } = render(<Markdown text={diagram} />);
    await waitFor(() =>
      expect(container.querySelector("svg[data-x]")).not.toBeNull(),
    );
    expect(mermaid.initialize.mock.calls[0]?.[0]).toMatchObject({
      securityLevel: "strict",
      theme: "base",
    });
    fireEvent.click(screen.getByRole("button", { name: "看原始碼" }));
    expect(container.querySelector(".md-code")?.textContent).toContain("A->>B");
  });

  it("falls_back_to_source_when_it_cannot_draw", async () => {
    mermaid.render.mockRejectedValue(new Error("bad"));
    const { container } = render(<Markdown text={diagram} />);
    await waitFor(() =>
      expect(screen.getByText("圖畫不出來：bad")).toBeTruthy(),
    );
    expect(container.querySelector(".md-code")?.textContent).toContain(
      "sequenceDiagram",
    );
  });

  // FR-chat-23
  it("waits_for_the_fence_to_close_while_streaming", () => {
    const { container } = render(
      <Markdown text={"```mermaid\ngraph TD"} streaming />,
    );
    expect(container.querySelector(".md-code")).not.toBeNull();
    expect(mermaid.render).not.toHaveBeenCalled();
  });
});

describe("formulas", () => {
  // FR-chat-27
  it("loads_katex_only_for_replies_with_a_formula", async () => {
    const plain = render(<Markdown text="沒有公式" />);
    expect(plain.container.querySelector(".katex")).toBeNull();
    cleanup();
    const { container } = render(<Markdown text={"能量 $E=mc^2$"} />);
    await waitFor(() =>
      expect(container.querySelector(".katex")).not.toBeNull(),
    );
  });
});
