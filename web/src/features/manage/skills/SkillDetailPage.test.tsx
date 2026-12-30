import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { t } from "../../../i18n";
import { fakeApi, reply } from "../../../lib/fakeApi.testutil";
import { resetToasts } from "../../../ui/toastStore";
import { SkillDetailPage } from "./SkillDetailPage";
import { detail, info } from "./skills.testutil";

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

const MD = "---\nname: xlsx\ndescription: d\n---\nbody";

function routes(extra: Record<string, unknown> = {}) {
  return fakeApi({
    "GET /skills/:id": detail(),
    "GET /bots": { bots: [{ id: 1, name: "Ann" }] },
    "GET /skills/:id/file": { path: "SKILL.md", text: MD },
    ...extra,
  });
}

describe("SkillDetailPage", () => {
  it("shows_who_knows_it_versions_and_files", async () => {
    routes();
    render(<SkillDetailPage id={7} />);
    expect(await screen.findByRole("heading", { name: "xlsx" })).toBeTruthy();
    expect(screen.getByText("Ann", { selector: ".sk-plain" })).toBeTruthy();
    expect(
      screen.getByText(t("skills.note.edit"), { exact: false }),
    ).toBeTruthy();
    expect(screen.getByText(t("skills.detail.current"))).toBeTruthy();
    fireEvent.click(screen.getByText(/scripts\/run\.py/));
  });

  // FR-skill-4
  it("editing_skill_md_saves_a_new_version", async () => {
    const api = routes({ "PUT /skills/:id/md": { id: 7, version: 3 } });
    render(<SkillDetailPage id={7} />);
    const area = (await screen.findByLabelText(
      t("skills.detail.mdLabel"),
    )) as HTMLTextAreaElement;
    await waitFor(() => expect(area.value).toBe(MD));
    const save = screen.getByRole("button", {
      name: t("skills.detail.saveNew"),
    });
    expect((save as HTMLButtonElement).disabled).toBe(true);
    fireEvent.change(area, { target: { value: `${MD}\nmore` } });
    fireEvent.click(save);
    await waitFor(() =>
      expect(api.called("PUT /skills/:id/md")).toHaveLength(1),
    );
    expect(api.called("PUT /skills/:id/md")[0]?.body).toEqual({
      text: `${MD}\nmore`,
    });
  });

  it("a_diff_that_cannot_be_read_says_so_instead_of_looking_the_same", async () => {
    routes({ "GET /skills/:id/diff": () => reply(500, {}) });
    render(<SkillDetailPage id={7} />);
    fireEvent.click(
      await screen.findByRole("button", { name: t("skills.detail.diff") }),
    );
    expect(await screen.findByRole("alert")).toBeTruthy();
  });

  // FR-skill-4, FR-skill-22
  it("an_older_version_shows_the_diff_and_goes_back", async () => {
    const api = routes({
      "GET /skills/:id/diff": {
        changes: [
          { path: "SKILL.md", kind: "changed", lines: ["- old", "+ new"] },
        ],
      },
      "POST /skills/:id/restore": { id: 7, version: 3 },
    });
    render(<SkillDetailPage id={7} />);
    fireEvent.click(
      await screen.findByRole("button", { name: t("skills.detail.diff") }),
    );
    expect(await screen.findByText("+ new")).toBeTruthy();
    expect(api.called("GET /skills/:id/diff")[0]?.url.search).toContain(
      "from=1&to=2",
    );
    fireEvent.click(
      screen.getByRole("button", {
        name: t("skills.detail.restoreTo", { n: 1 }),
      }),
    );
    await waitFor(() =>
      expect(api.called("POST /skills/:id/restore")).toHaveLength(1),
    );
    expect(api.called("POST /skills/:id/restore")[0]?.body).toEqual({
      version: 1,
    });
  });

  // FR-skill-16
  it("trust_is_for_every_bot_and_asks_again_when_scripts_were_added", async () => {
    const api = routes({
      "POST /skills/:id/trust": { rules: [], skipped: [] },
    });
    render(<SkillDetailPage id={7} />);
    expect(
      await screen.findByText(t("skills.trust.again", { n: 1 })),
    ).toBeTruthy();
    fireEvent.click(
      screen.getByRole("button", { name: t("skills.trust.button") }),
    );
    await waitFor(() =>
      expect(api.called("POST /skills/:id/trust")).toHaveLength(1),
    );
    expect(api.called("POST /skills/:id/trust")[0]?.body).toEqual({});
  });

  // FR-skill-17
  it("allowed_tools_are_shown_and_become_rules_only_on_the_button", async () => {
    const api = routes({
      "POST /skills/:id/allowed-tools/rules": { rules: [], skipped: ["Read"] },
    });
    render(<SkillDetailPage id={7} />);
    expect(await screen.findByText(/frobnicate/)).toBeTruthy();
    expect(api.called("POST /skills/:id/allowed-tools/rules")).toHaveLength(0);
    fireEvent.click(
      screen.getByRole("button", { name: t("skills.trust.addRules") }),
    );
    await waitFor(() =>
      expect(api.called("POST /skills/:id/allowed-tools/rules")).toHaveLength(
        1,
      ),
    );
  });

  it("a_missing_skill_says_so_and_retries", async () => {
    fakeApi({ "GET /bots": { bots: [] } });
    render(<SkillDetailPage id={7} />);
    expect(await screen.findByRole("alert")).toBeTruthy();
  });

  // INV-evo-3
  it("shows_quality_summary_and_settled_use_outcomes", async () => {
    routes({
      "GET /skills/:id": detail({
        skill: info(7, "xlsx", {
          stats: {
            ok: 2,
            failed: 3,
            stopped: 1,
            current_ok: 0,
            current_failed: 3,
            fail_streak: 3,
            needs_attention: true,
          },
        }),
        uses: [
          {
            bot_id: 1,
            thread_id: 9,
            used_ms: 3000,
            version: 2,
            outcome: "failed",
          },
        ],
      }),
    });
    render(<SkillDetailPage id={7} />);
    expect(
      await screen.findByText(
        t("skills.quality.rate", { pct: 40, ok: 2, total: 5 }),
      ),
    ).toBeTruthy();
    expect(
      screen.getByText(t("skills.quality.needsAttention", { n: 3 })),
    ).toBeTruthy();
    expect(screen.getByText(t("skills.outcome.failed"))).toBeTruthy();
  });

  // INV-evo-4
  it("toggles_slash_visibility_and_locks_it_on_for_manual_skills", async () => {
    const api = routes({
      "GET /skills/:id": detail({
        skill: info(7, "xlsx", { source: "bot", slash_visible: false }),
      }),
      "PUT /skills/:id/slash": { id: 7, slash_visible: true },
    });
    render(<SkillDetailPage id={7} />);
    const sw = await screen.findByRole("switch", {
      name: t("skills.detail.slashToggle", { name: "xlsx" }),
    });
    expect(sw.getAttribute("aria-checked")).toBe("false");
    fireEvent.click(sw);
    await waitFor(() =>
      expect(api.called("PUT /skills/:id/slash")).toHaveLength(1),
    );
    expect(api.called("PUT /skills/:id/slash")[0]?.body).toEqual({
      visible: true,
    });

    cleanup();
    routes({
      "GET /skills/:id": detail({
        skill: info(7, "plan", { manual: true, slash_visible: true }),
      }),
    });
    render(<SkillDetailPage id={7} />);
    const manualSw = await screen.findByRole("switch", {
      name: t("skills.detail.slashToggle", { name: "plan" }),
    });
    expect((manualSw as HTMLButtonElement).disabled).toBe(true);
    expect(screen.getByText(t("skills.detail.slashManualHint"))).toBeTruthy();
  });
});
