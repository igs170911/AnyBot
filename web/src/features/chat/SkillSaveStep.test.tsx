import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { t } from "../../i18n";
import { fakeApi, reply } from "../../lib/fakeApi.testutil";
import { SkillSaveStep } from "./SkillSaveStep";

beforeEach(() => {
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe() {}
      unobserve() {}
      disconnect() {}
    },
  );
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const card = {
  id: 5,
  source: "bot",
  source_ref: "1",
  name: "weekly",
  description: "each week",
  files: [],
  scripts: 0,
  update: null,
  bots: [],
};

describe("SkillSaveStep", () => {
  // FR-skill-18
  it("a_waiting_draft_opens_the_confirm_card_with_the_editor", async () => {
    fakeApi({ "GET /skills/pending/:id": card });
    render(<SkillSaveStep pendingId={5} name="weekly" />);
    fireEvent.click(
      await screen.findByRole("button", {
        name: new RegExp(t("skills.save.review")),
      }),
    );
    expect(await screen.findByRole("dialog", { name: "weekly" })).toBeTruthy();
    expect(
      screen.getByRole("button", { name: t("skills.card.edit") }),
    ).toBeTruthy();
  });

  it("a_handled_draft_only_says_so", async () => {
    fakeApi({ "GET /skills/pending/:id": () => reply(404, {}) });
    render(<SkillSaveStep pendingId={5} name="weekly" />);
    expect(await screen.findByText(t("skills.save.gone"))).toBeTruthy();
    expect(screen.queryByRole("button")).toBeNull();
  });
});
