import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { t } from "../../i18n";
import type { StepLine } from "../../lib/chatTypes";
import { Steps } from "./Steps";

afterEach(cleanup);

const line = (over: Partial<StepLine>): StepLine => ({
  id: "c1",
  name: "use_skill",
  args: { name: "xlsx" },
  state: "done",
  result: "做法",
  duration_ms: 5,
  seq: 1,
  ...over,
});

describe("Steps", () => {
  // FR-skill-13
  it("a_use_skill_step_reads_used_the_skill_and_links_to_its_page", () => {
    const detail = { kind: "skill" as const, skill_id: 7, skill: "xlsx" };
    render(<Steps steps={[line({ detail })]} />);
    const link = screen.getByRole("link", {
      name: t("skills.used", { name: "xlsx" }),
    });
    expect(link.getAttribute("href")).toBe("#/manage/skills/7");
  });

  it("other_tools_keep_the_normal_line", () => {
    render(
      <Steps steps={[line({ name: "shell", args: { command: "ls" } })]} />,
    );
    expect(screen.queryByRole("link")).toBeNull();
    expect(screen.getByText("shell")).toBeTruthy();
  });
});
