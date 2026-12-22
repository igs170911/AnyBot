import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { t } from "../../../i18n";
import { fakeApi } from "../../../lib/fakeApi.testutil";
import { ToastHost } from "../../../ui/Toast";
import { resetToasts } from "../../../ui/toastStore";
import { AddSkill } from "./AddSkill";
import { card } from "./skills.testutil";

beforeEach(() => {
  vi.stubGlobal("matchMedia", () => ({
    matches: false,
    addEventListener() {},
    removeEventListener() {},
  }));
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

const market = {
  skills: [
    {
      key: "b1",
      name: "news",
      description: "d",
      kind: "builtin",
      reference: "news",
      state: "new",
      skill_id: null,
    },
    {
      key: "pdf",
      name: "pdf",
      description: "Read PDF",
      kind: "builtin",
      reference: "pdf",
      state: "added",
      skill_id: 1,
    },
    {
      key: "g1",
      name: "docx",
      description: "d",
      kind: "github",
      reference: "a/b/c",
      state: "update",
      skill_id: 3,
    },
  ],
};

describe("AddSkill", () => {
  // FR-skill-8
  it("the_market_shows_new_added_and_update", async () => {
    fakeApi({ "GET /skills/market": market });
    render(<AddSkill />);
    expect(await screen.findByText("news")).toBeTruthy();
    expect(screen.getByText(t("skills.add.joined"))).toBeTruthy();
    // a known entry is said in the page's language, another one as it came
    expect(screen.getByText(t("skills.market.pdf"))).toBeTruthy();
    expect(screen.queryByText("Read PDF")).toBeNull();
    expect(screen.getAllByText("d")).toHaveLength(2);
    expect(
      screen.getByRole("button", { name: t("skills.add.update") }),
    ).toBeTruthy();
    expect(screen.getByText(t("skills.add.builtin"))).toBeTruthy();
    expect(screen.getByText(t("skills.add.anthropic"))).toBeTruthy();
  });

  // FR-skill-6, NFR-skill-5
  it("a_market_skill_waits_on_a_card_and_is_installed_only_by_the_button", async () => {
    const api = fakeApi({
      "GET /skills/market": market,
      "POST /skills/pending/market": card({ name: "news" }),
      "POST /skills/pending/:id/install": {
        id: 11,
        name: "news",
        version: 1,
        updated: false,
      },
      "GET /skills/pending/:id/file": {
        path: "scripts/run.py",
        text: "print(1)",
      },
    });
    render(<AddSkill />);
    fireEvent.click(
      await screen.findByRole("button", { name: t("skills.add.join") }),
    );
    expect(await screen.findByRole("dialog")).toBeTruthy();
    expect(screen.getByText("make sheets")).toBeTruthy();
    expect(
      screen.getByText(t("skills.card.bots", { names: "Ann" })),
    ).toBeTruthy();
    expect(api.called("POST /skills/pending/:id/install")).toHaveLength(0);
    fireEvent.click(
      screen.getByRole("button", { name: t("skills.card.files", { n: 2 }) }),
    );
    fireEvent.click(screen.getByRole("button", { name: /scripts\/run\.py/ }));
    expect(await screen.findByText("print(1)")).toBeTruthy();
    fireEvent.click(
      within(screen.getByRole("dialog")).getByRole("button", {
        name: t("skills.card.install"),
      }),
    );
    await waitFor(() =>
      expect(api.called("POST /skills/pending/:id/install")).toHaveLength(1),
    );
  });

  // FR-skill-6
  it("the_same_name_says_the_versions_and_what_differs_and_cancel_throws_it_away", async () => {
    const api = fakeApi({
      "GET /skills/market": { skills: [] },
      "POST /skills/pending/github": card({
        update: {
          skill_id: 3,
          from: 3,
          to: 4,
          changes: [
            { path: "SKILL.md", kind: "changed", lines: ["- a", "+ b"] },
          ],
        },
      }),
      "DELETE /skills/pending/:id": { id: 5 },
    });
    render(<AddSkill />);
    fireEvent.change(
      await screen.findByLabelText(t("skills.add.remoteLabel")),
      {
        target: { value: "a/b/c" },
      },
    );
    fireEvent.click(
      screen.getByRole("button", { name: t("skills.add.install") }),
    );
    expect(
      await screen.findByText(t("skills.card.versions", { from: 3, to: 4 })),
    ).toBeTruthy();
    expect(screen.getByText("+ b")).toBeTruthy();
    expect(api.called("POST /skills/pending/github")[0]?.body).toEqual({
      source: "a/b/c",
    });
    fireEvent.click(screen.getByRole("button", { name: t("common.cancel") }));
    await waitFor(() =>
      expect(api.called("DELETE /skills/pending/:id")).toHaveLength(1),
    );
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  // NFR-skill-4
  it("a_refused_pack_says_why_and_shows_no_card", async () => {
    const { reply } = await import("../../../lib/fakeApi.testutil");
    fakeApi({
      "GET /skills/market": { skills: [] },
      "POST /skills/pending/zip": () =>
        reply(400, {
          error: "x",
          code: "skill_path_outside",
          params: { path: "../x" },
        }),
    });
    render(
      <>
        <AddSkill />
        <ToastHost />
      </>,
    );
    const input = (await screen.findByLabelText(t("skills.add.zip"), {
      selector: "input",
    })) as HTMLInputElement;
    fireEvent.change(input, {
      target: {
        files: [new File(["x"], "a.zip", { type: "application/zip" })],
      },
    });
    expect(await screen.findByText(/\.\.\/x/)).toBeTruthy();
    expect(screen.queryByRole("dialog")).toBeNull();
  });
});
