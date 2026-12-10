import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { t } from "../../../i18n";
import { fakeApi } from "../../../lib/fakeApi.testutil";
import { Diagnostics } from "./Diagnostics";
import { uptimeText } from "./uptime";

afterEach(cleanup);

function show() {
  render(<Diagnostics />);
}

function routes(problems: string[]) {
  return {
    "GET /system/runtime": {
      version: "0.1.0",
      uptime_secs: 3700,
      bind: "0.0.0.0",
      port: 7700,
    },
    "GET /system/jobs": {
      jobs: [
        {
          kind: "flow",
          ref_id: 3,
          name: "晨報",
          next_ms: 4_000_000_000_000,
          last_ms: 1_000_000_000_000,
          fails: 0,
          paused: false,
          paused_why: "",
        },
        {
          kind: "backup",
          ref_id: 0,
          name: "",
          next_ms: null,
          last_ms: null,
          fails: 0,
          paused: true,
          paused_why: "",
        },
      ],
    },
    "POST /system/db-check": { ok: problems.length === 0, problems },
  };
}

describe("Diagnostics", () => {
  // FR-set-28
  it("shows_how_long_it_has_run", async () => {
    fakeApi(routes([]));
    show();
    expect(await screen.findByText(uptimeText(3700))).toBeTruthy();
  });

  // ARCH-8
  it("lists_the_background_jobs_with_next_run_and_last_result", async () => {
    fakeApi(routes([]));
    show();
    const list = await screen.findByRole("list", {
      name: t("system.diag.jobs"),
    });
    expect(list.textContent).toContain(t("system.diag.kind.flow"));
    expect(list.textContent).toContain("晨報");
    expect(list.textContent).toContain(t("system.diag.jobPaused"));
    expect(list.textContent).toContain(t("system.diag.jobNever"));
    expect(list.querySelectorAll("li")).toHaveLength(2);
  });

  // FR-set-28
  it("the_database_check_says_sound_or_lists_the_problems", async () => {
    const api = fakeApi(routes([]));
    show();
    fireEvent.click(
      screen.getByRole("button", { name: t("system.diag.check") }),
    );
    expect((await screen.findByRole("status")).textContent).toBe(
      t("system.diag.dbOk"),
    );
    expect(api.called("POST /system/db-check")).toHaveLength(1);
    cleanup();
    fakeApi(routes(["row 3 missing from index x"]));
    show();
    fireEvent.click(
      screen.getByRole("button", { name: t("system.diag.check") }),
    );
    await waitFor(() =>
      expect(screen.getByRole("status").textContent).toContain("row 3"),
    );
  });
});
