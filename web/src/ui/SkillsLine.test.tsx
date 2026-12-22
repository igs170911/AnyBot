import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { t } from "../i18n";
import { fakeApi, reply } from "../lib/fakeApi.testutil";
import { SkillsLine } from "./SkillsLine";
import { currentToasts, resetToasts } from "./toastStore";

afterEach(cleanup);
const skill = (id: number, name: string) => ({
  id,
  name,
  description: "",
  source: "builtin",
  enabled: true,
  version: 1,
  uses: 0,
  scripts: 0,
  last_used_ms: null,
  last_thread_id: null,
  deleted_ms: null,
});

describe("SkillsLine", () => {
  it("a_tick_that_could_not_be_saved_goes_back_and_the_other_ticks_stay", async () => {
    const api = fakeApi({
      "GET /skills": { skills: [skill(1, "pdf"), skill(2, "xlsx")] },
      "GET /bots/3/skill-ticks": { ids: [2] },
      "PUT /bots/3/skill-ticks": () => reply(500, { error: "disk is full" }),
    });
    render(
      <SkillsLine
        botId={3}
        settings={{ "bot.skills.mode": { value: "selected", source: "bot" } }}
        set={vi.fn()}
      />,
    );
    const pdf = await screen.findByRole("switch", { name: "pdf" });
    const on = (name: string) =>
      screen.getByRole("switch", { name }).getAttribute("aria-checked");
    fireEvent.click(pdf);
    expect(on("pdf")).toBe("true");
    await waitFor(() =>
      expect(currentToasts()[0]?.text).toContain("disk is full"),
    );
    expect([on("pdf"), on("xlsx")]).toEqual(["false", "true"]);
    api.on("PUT /bots/3/skill-ticks", (b: unknown) => b);
    act(() => currentToasts()[0]?.retry?.());
    await waitFor(() => expect(currentToasts()[0]?.kind).toBe("saved"));
    expect([on("pdf"), on("xlsx")]).toEqual(["true", "true"]);
    resetToasts();
  });

  // FR-skill-9, FR-bot-19
  it("all_is_the_default_and_ticking_is_listed_only_for_the_ticked_mode", async () => {
    const api = fakeApi({
      "GET /skills": { skills: [skill(1, "pdf"), skill(2, "xlsx")] },
      "GET /bots/3/skill-ticks": { ids: [2] },
      "PUT /bots/3/skill-ticks": { ids: [1, 2] },
    });
    const set = vi.fn();
    const { rerender } = render(
      <SkillsLine botId={3} settings={{}} set={set} />,
    );
    expect(
      (
        screen.getByRole("radio", {
          name: t("skills.mine.all"),
        }) as HTMLInputElement
      ).checked,
    ).toBe(true);
    expect(screen.queryByRole("switch")).toBeNull();
    fireEvent.click(
      screen.getByRole("radio", { name: t("skills.mine.ticked") }),
    );
    expect(set.mock.calls[0]?.slice(0, 2)).toEqual([
      "bot.skills.mode",
      "selected",
    ]);
    rerender(
      <SkillsLine
        botId={3}
        settings={{ "bot.skills.mode": { value: "selected", source: "bot" } }}
        set={set}
      />,
    );
    const pdf = await screen.findByRole("switch", { name: "pdf" });
    expect(
      screen.getByRole("switch", { name: "xlsx" }).getAttribute("aria-checked"),
    ).toBe("true");
    fireEvent.click(pdf);
    await waitFor(() =>
      expect(api.called("PUT /bots/3/skill-ticks")).toHaveLength(1),
    );
  });
});
