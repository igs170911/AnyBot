import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { t } from "../../i18n";
import { api } from "../../lib/api";
import type { MarginNote } from "../../lib/chatTypes";
import { LearnedSkill, unlearn } from "./LearnedSkill";

beforeEach(() => {
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe() {}
      disconnect() {}
      unobserve() {}
    },
  );
});
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

const learned = (over: Partial<MarginNote> = {}): MarginNote => ({
  note_id: 7,
  title: "shop 註冊",
  action: "skill",
  version: 1,
  before: null,
  text: "學會在 shop 註冊",
  ...over,
});

describe("LearnedSkill", () => {
  // M4-29.5
  it("not_this_deletes_a_new_skill_and_puts_back_a_changed_one", async () => {
    const del = vi.spyOn(api, "deleteSkill").mockResolvedValue({ id: 7 });
    const back = vi
      .spyOn(api, "restoreSkill")
      .mockResolvedValue({ id: 7, version: 3 });
    await unlearn(learned());
    expect(del).toHaveBeenCalledWith(7);
    await unlearn(learned({ version: 2, before: 1 }));
    expect(back).toHaveBeenCalledWith(7, 1);
  });

  // M4-29.5
  it("a_better_version_says_so_and_not_this_is_in_the_menu", async () => {
    const back = vi
      .spyOn(api, "restoreSkill")
      .mockResolvedValue({ id: 7, version: 3 });
    render(<LearnedSkill note={learned({ version: 2, before: 1 })} />);
    expect(
      screen.getByText(
        t("skills.learned.updated", { name: "shop 註冊", n: 2 }),
      ),
    ).toBeTruthy();
    fireEvent.click(screen.getByLabelText("更多"));
    fireEvent.click(screen.getByText(t("skills.learned.undo")));
    await vi.waitFor(() => expect(back).toHaveBeenCalledWith(7, 1));
    await vi.waitFor(() =>
      expect(screen.getAllByText(/已拿掉/).length).toBeGreaterThan(0),
    );
  });
});
