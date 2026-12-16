import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { api } from "../../lib/api";
import type { StepLine } from "../../lib/chatTypes";
import { StepResult } from "./StepResult";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const step = (over: Partial<StepLine>): StepLine => ({
  id: "c1",
  name: "read",
  args: {},
  state: "done",
  result: "start",
  duration_ms: 5,
  seq: 9,
  ...over,
});

describe("StepResult", () => {
  it("a_cut_result_shows_its_start_then_the_whole_once_read", async () => {
    const whole = vi
      .spyOn(api, "stepResult")
      .mockResolvedValue({ result: "start and the rest" });
    vi.spyOn(api, "stepPrompt").mockReturnValue(new Promise(() => {}));
    render(<StepResult step={step({ cut: true })} threadId={4} />);
    expect(screen.getByText("start…")).toBeTruthy();
    expect(await screen.findByText("start and the rest")).toBeTruthy();
    expect(whole).toHaveBeenCalledWith(4, 9);
  });

  it("a_whole_result_is_not_read_again", () => {
    const whole = vi.spyOn(api, "stepResult");
    vi.spyOn(api, "stepPrompt").mockReturnValue(new Promise(() => {}));
    render(<StepResult step={step({})} threadId={4} />);
    expect(screen.getByText("start")).toBeTruthy();
    expect(whole).not.toHaveBeenCalled();
  });

  it("a_diff_without_text_shows_the_file_but_no_empty_diff_box", () => {
    vi.spyOn(api, "stepPrompt").mockReturnValue(new Promise(() => {}));
    const detail = (diff: string) =>
      step({
        detail: {
          kind: "diff",
          path: "a.md",
          created: false,
          added: 0,
          removed: 0,
          diff,
          cut: false,
        },
      });
    const { container, rerender } = render(
      <StepResult step={detail("")} threadId={4} />,
    );
    expect(container.querySelector(".step-diff-head")).not.toBeNull();
    expect(container.querySelector(".step-diff-body")).toBeNull();
    expect(container.querySelector(".diff-add")).toBeNull();
    rerender(
      <StepResult step={detail("@@ -1 +1 @@\n-a\n+b\n")} threadId={4} />,
    );
    expect(container.querySelector(".step-diff-body")).not.toBeNull();
  });
});
