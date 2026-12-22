import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { t } from "../i18n";
import type { InstallCard } from "../lib/api";
import { fakeApi } from "../lib/fakeApi.testutil";
import { SkillConfirm } from "./SkillConfirm";
import { currentToasts, resetToasts } from "./toastStore";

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
  resetToasts();
  vi.unstubAllGlobals();
});

const card: InstallCard = {
  id: 5,
  source: "bot",
  source_ref: "1",
  name: "weekly",
  description: "each week",
  files: [{ path: "SKILL.md", size: 80, script: false }],
  scripts: 0,
  update: null,
  bots: [{ id: 1, name: "Ann" }],
};

describe("SkillConfirm", () => {
  // FR-skill-18
  it("a_changed_skill_md_is_sent_first_and_the_new_card_is_installed", async () => {
    const api = fakeApi({
      "GET /skills/pending/:id/file": { path: "SKILL.md", text: "old" },
      "PUT /skills/pending/:id/md": { ...card, id: 6 },
      "POST /skills/pending/:id/install": {
        id: 9,
        name: "weekly",
        version: 1,
        updated: false,
      },
    });
    const done = vi.fn();
    render(
      <SkillConfirm
        card={card}
        editable
        close={() => undefined}
        installed={done}
      />,
    );
    fireEvent.click(
      screen.getByRole("button", { name: t("skills.card.edit") }),
    );
    const area = (await screen.findByLabelText(
      t("skills.card.mdLabel"),
    )) as HTMLTextAreaElement;
    await waitFor(() => expect(area.value).toBe("old"));
    fireEvent.change(area, { target: { value: "new" } });
    fireEvent.click(
      screen.getByRole("button", { name: t("skills.card.install") }),
    );
    await waitFor(() => expect(done).toHaveBeenCalled());
    expect(api.called("PUT /skills/pending/:id/md")[0]?.body).toEqual({
      text: "new",
    });
    expect(api.called("POST /skills/pending/:id/install")[0]?.path).toContain(
      "/6/",
    );
  });

  // FR-skill-18
  it("an_unchanged_skill_md_installs_the_card_as_it_is", async () => {
    const api = fakeApi({
      "GET /skills/pending/:id/file": { path: "SKILL.md", text: "same" },
      "POST /skills/pending/:id/install": {
        id: 9,
        name: "weekly",
        version: 1,
        updated: false,
      },
    });
    const done = vi.fn();
    render(
      <SkillConfirm
        card={card}
        editable
        close={() => undefined}
        installed={done}
      />,
    );
    fireEvent.click(
      screen.getByRole("button", { name: t("skills.card.edit") }),
    );
    await screen.findByLabelText(t("skills.card.mdLabel"));
    fireEvent.click(
      screen.getByRole("button", { name: t("skills.card.install") }),
    );
    await waitFor(() => expect(done).toHaveBeenCalled());
    expect(api.called("PUT /skills/pending/:id/md")).toHaveLength(0);
  });

  it.each([
    { update: null, undo: "DELETE /skills/:id", body: undefined },
    {
      update: { skill_id: 9, from: 3, to: 4, changes: [] },
      undo: "POST /skills/:id/restore",
      body: { version: 3 },
    },
  ])(
    "undo_takes_back_only_what_was_done ($undo)",
    async ({ update, undo, body }) => {
      const api = fakeApi({
        "POST /skills/pending/:id/install": {
          id: 9,
          name: "weekly",
          version: update ? 4 : 1,
          updated: update !== null,
        },
        "DELETE /skills/:id": { id: 9 },
        "POST /skills/:id/restore": { id: 9, version: 5 },
      });
      render(
        <SkillConfirm
          card={{ ...card, update }}
          close={() => undefined}
          installed={() => undefined}
        />,
      );
      fireEvent.click(
        screen.getByRole("button", {
          name: t(update ? "skills.card.update" : "skills.card.install"),
        }),
      );
      await waitFor(() => expect(currentToasts()[0]?.undo).toBeTruthy());
      currentToasts()[0]?.undo?.();
      await waitFor(() => expect(api.called(undo)[0]?.path).toContain("/9"));
      expect(api.calls).toHaveLength(2);
      if (body) expect(api.called(undo)[0]?.body).toEqual(body);
    },
  );

  it("the_plain_card_has_no_editor", () => {
    fakeApi({});
    render(
      <SkillConfirm
        card={card}
        close={() => undefined}
        installed={() => undefined}
      />,
    );
    expect(
      screen.queryByRole("button", { name: t("skills.card.edit") }),
    ).toBeNull();
    expect(screen.getByText("each week")).toBeTruthy();
  });
});
