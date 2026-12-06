import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { t } from "../i18n";
import type { ImportPreview, ImportReport } from "../lib/api";
import { fakeApi, reply } from "../lib/fakeApi.testutil";
import { ImportDialog } from "./ImportDialog";

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

const preview: ImportPreview = {
  folder: "/old",
  screen_end: null,
  key_found: true,
  bots: 3,
  groups: 0,
  providers: 4,
  keys: 3,
  keys_locked: [],
  threads: 3,
  messages: 58,
  memories: 2,
  skills: 3,
  vault: 0,
  vault_locked: false,
  pages: 5,
  orphan_pages: 4,
  mcp: 4,
  other: [{ kind: "routines", count: 2 }],
  rules: 2,
  permission_switches: [],
  chatgpt: false,
  skipped: [{ name: "docs.db", bytes: 1024, why: "cache" }],
  already: { bot: 1 },
};

const report: ImportReport = {
  counts: { bots: 3, messages: 58 },
  already: {},
  keys_locked: ["xai"],
  reused: [],
  unknown_services: [],
  skills_pending: [{ id: 4, name: "notes-helper" }],
  skills_refused: [],
  secrets_refused: [],
  rules: 2,
  switches: [],
  relogin: true,
  chatgpt: false,
  groups: 0,
  left: [],
  files: [],
};

const batch = (state: string) => ({
  id: 7,
  source: "/old",
  started_ms: 1,
  finished_ms: 2,
  state,
  report,
});

describe("ImportDialog", () => {
  // FR-mig-2, 4: the folder found is filled in; the preview counts and says what to heed
  it("previews_the_found_folder", async () => {
    const api = fakeApi({
      "GET /import": { found: "/old", progress: null, batches: [] },
      "POST /import/preview": preview,
    });
    render(<ImportDialog onClose={() => {}} />);
    const field = await screen.findByLabelText(t("oldImport.folder"));
    await waitFor(() => expect((field as HTMLInputElement).value).toBe("/old"));
    fireEvent.click(
      screen.getByRole("button", { name: t("oldImport.preview") }),
    );
    const p = await screen.findByTestId("import-preview");
    expect(p.textContent).toContain(
      t("oldImport.threadsValue", { n: 3, m: 58 }),
    );
    expect(p.textContent).toContain(t("oldImport.already", { n: 1 }));
    expect(p.textContent).toContain(t("oldImport.orphans", { n: 4 }));
    expect(api.called("POST /import/preview")[0].body).toEqual({
      path: "/old",
    });
  });

  it("a_folder_without_old_data_says_so", async () => {
    fakeApi({
      "GET /import": { found: null, progress: null, batches: [] },
      "POST /import/preview": reply(400, {
        error: "x",
        code: "import_no_state",
      }),
    });
    render(<ImportDialog onClose={() => {}} />);
    expect(await screen.findByText(t("oldImport.docker"))).toBeTruthy();
    fireEvent.change(screen.getByLabelText(t("oldImport.folder")), {
      target: { value: "/nothing" },
    });
    fireEvent.click(
      screen.getByRole("button", { name: t("oldImport.preview") }),
    );
    expect((await screen.findByRole("alert")).textContent).toContain(
      t("err.import_no_state"),
    );
  });

  // FR-mig-5, 8: importing shows progress, then the report with the skills waiting and what to do
  it("imports_then_shows_the_report", async () => {
    let state = "idle";
    const api = fakeApi({
      "GET /import": () => ({
        found: "/old",
        progress: {
          batch: 7,
          state,
          step: "bots",
          done: 2,
          total: 9,
          why: null,
        },
        batches: state === "running" ? [] : [batch("done")],
      }),
      "POST /import/preview": preview,
      "POST /import": { ok: true },
    });
    const done = vi.fn();
    render(<ImportDialog onClose={() => {}} done={done} />);
    await screen.findByLabelText(t("oldImport.folder"));
    fireEvent.change(screen.getByLabelText(t("oldImport.folder")), {
      target: { value: "/old" },
    });
    fireEvent.click(
      screen.getByRole("button", { name: t("oldImport.preview") }),
    );
    await screen.findByTestId("import-preview");
    state = "running";
    fireEvent.click(screen.getByRole("button", { name: t("oldImport.go") }));
    expect((await screen.findByRole("status")).textContent).toContain(
      t("oldImport.running"),
    );
    state = "done";
    const r = await screen.findByTestId("import-report", {}, { timeout: 3000 });
    expect(r.textContent).toContain("notes-helper");
    expect(r.textContent).toContain(t("oldImport.todoKey", { service: "xai" }));
    expect(r.textContent).toContain(t("oldImport.todoRelogin"));
    expect(done).toHaveBeenCalled();
    expect(api.called("POST /import")).toHaveLength(1);
  });

  // FR-mig-7: the last import's report can be opened and taken back, after a confirmation
  it("takes_the_last_import_back_after_asking", async () => {
    const api = fakeApi({
      "GET /import": { found: null, progress: null, batches: [batch("done")] },
      "POST /import/:id/undo": { removed: 12 },
    });
    render(<ImportDialog onClose={() => {}} />);
    fireEvent.click(
      await screen.findByRole("button", { name: t("oldImport.seeReport") }),
    );
    await screen.findByTestId("import-report");
    fireEvent.click(screen.getByRole("button", { name: t("oldImport.undo") }));
    expect(screen.getByText(t("oldImport.undoBody"))).toBeTruthy();
    fireEvent.click(
      screen.getByRole("button", { name: t("oldImport.undoGo") }),
    );
    expect(
      await screen.findByText(t("oldImport.undone", { n: 12 })),
    ).toBeTruthy();
    expect(api.called("POST /import/:id/undo")[0].path).toBe("/import/7/undo");
  });

  it("opens_on_a_running_import_and_shows_a_failure_why", async () => {
    let state = "running";
    fakeApi({
      "GET /import": () => ({
        found: null,
        progress: {
          batch: 7,
          state,
          step: "bots",
          done: 1,
          total: 4,
          why: "disk full",
        },
        batches: state === "running" ? [] : [batch("failed")],
      }),
    });
    render(<ImportDialog onClose={() => {}} />);
    const s = await screen.findByRole("status");
    expect(s.textContent).toContain(t("oldImport.running"));
    state = "failed";
    const alert = await screen.findByRole("alert", {}, { timeout: 3000 });
    expect(alert.textContent).toContain("disk full");
    // a failed batch cannot be taken back
    expect(
      screen.queryByRole("button", { name: t("oldImport.undo") }),
    ).toBeNull();
  });

  it("a_refused_start_shows_the_reason_and_stays_on_the_preview", async () => {
    fakeApi({
      "GET /import": { found: "/old", progress: null, batches: [] },
      "POST /import/preview": preview,
      "POST /import": reply(409, { error: "busy", code: "import_busy" }),
    });
    render(<ImportDialog onClose={() => {}} />);
    await screen.findByLabelText(t("oldImport.folder"));
    await waitFor(() =>
      expect(
        (screen.getByLabelText(t("oldImport.folder")) as HTMLInputElement)
          .value,
      ).toBe("/old"),
    );
    fireEvent.click(
      screen.getByRole("button", { name: t("oldImport.preview") }),
    );
    await screen.findByTestId("import-preview");
    fireEvent.click(screen.getByRole("button", { name: t("oldImport.go") }));
    expect((await screen.findByRole("alert")).textContent).toContain(
      t("err.import_busy"),
    );
    fireEvent.click(screen.getByRole("button", { name: t("oldImport.back") }));
    expect(screen.getByLabelText(t("oldImport.folder"))).toBeTruthy();
  });

  it("a_failed_undo_keeps_the_report_and_offers_a_retry", async () => {
    fakeApi({
      "GET /import": { found: null, progress: null, batches: [batch("done")] },
      "POST /import/:id/undo": reply(500, { error: "boom" }),
    });
    render(<ImportDialog onClose={() => {}} />);
    fireEvent.click(
      await screen.findByRole("button", { name: t("oldImport.seeReport") }),
    );
    await screen.findByTestId("import-report");
    fireEvent.click(screen.getByRole("button", { name: t("oldImport.undo") }));
    fireEvent.click(
      screen.getByRole("button", { name: t("oldImport.undoGo") }),
    );
    await waitFor(() =>
      expect(screen.queryByText(t("oldImport.undoBody"))).toBeNull(),
    );
    expect(screen.getByTestId("import-report")).toBeTruthy();
  });
});
