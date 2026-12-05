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
  fireEvent.click(screen.getByRole("button", { name: t("system.diag.title") }));
}

function routes(problems: string[]) {
  return {
    "GET /system/runtime": {
      version: "0.1.0",
      uptime_secs: 3700,
      bind: "0.0.0.0",
      port: 7700,
    },
    "POST /system/db-check": { ok: problems.length === 0, problems },
  };
}

describe("Diagnostics", () => {
  // FR-set-28
  it("shows_the_version_and_how_long_it_has_run", async () => {
    fakeApi(routes([]));
    show();
    expect(await screen.findByText("0.1.0")).toBeTruthy();
    expect(screen.getByText(uptimeText(3700))).toBeTruthy();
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
