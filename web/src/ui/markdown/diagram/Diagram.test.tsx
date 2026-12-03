import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { Diagram } from "./Diagram";
import { canvasHeight, isPhone } from "./size";

vi.mock("./MindMap", () => ({
  default: () => {
    throw new Error("viewer crashed");
  },
}));

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

describe("Diagram", () => {
  it("shows_the_source_when_a_viewer_throws", async () => {
    const quiet = vi
      .spyOn(console, "error")
      .mockImplementation(() => undefined);
    render(<Diagram kind="mindmap" code="# a" lang="markmap" />);
    expect(await screen.findByText("圖畫不出來：viewer crashed")).toBeTruthy();
    quiet.mockRestore();
  });
});

describe("canvasHeight", () => {
  it("caps_lower_on_a_phone", () => {
    vi.stubGlobal("matchMedia", (q: string) => ({
      matches: q.includes("600"),
    }));
    expect(isPhone()).toBe(true);
    expect(canvasHeight(900)).toBe(340);
    expect(canvasHeight(10)).toBe(220);
    vi.stubGlobal("matchMedia", () => ({ matches: false }));
    expect(canvasHeight(900)).toBe(460);
    vi.stubGlobal("matchMedia", undefined);
    expect(isPhone()).toBe(false);
  });
});
