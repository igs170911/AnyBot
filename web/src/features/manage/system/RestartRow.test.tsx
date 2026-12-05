import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { t } from "../../../i18n";
import { fakeApi, reply } from "../../../lib/fakeApi.testutil";
import { RestartRow } from "./RestartRow";

afterEach(cleanup);

function confirm() {
  fireEvent.click(
    screen.getByRole("button", { name: t("system.restart.label") }),
  );
  const dialog = screen.getByRole("dialog", {
    name: t("system.restart.title"),
  });
  const buttons = dialog.querySelectorAll("button");
  fireEvent.click(buttons[buttons.length - 1] as HTMLButtonElement);
}

describe("RestartRow", () => {
  // FR-set-28
  it("asks_first_then_restarts_and_waits", async () => {
    const api = fakeApi({
      "GET /settings/:key": { value: 7700, source: "db" },
      // the server is going away: the answer never comes back here
      "POST /system/restart": () => new Promise(() => {}),
    });
    render(<RestartRow />);
    confirm();
    expect(
      await screen.findByRole("button", { name: t("system.restart.busy") }),
    ).toHaveProperty("disabled", true);
    await waitFor(() =>
      expect(api.called("POST /system/restart")).toHaveLength(1),
    );
  });

  it("a_refused_restart_says_why", async () => {
    fakeApi({
      "GET /settings/:key": { value: 7700, source: "db" },
      "POST /system/restart": () => reply(500, {}),
    });
    render(<RestartRow />);
    confirm();
    expect(await screen.findByRole("alert")).toBeTruthy();
    expect(
      screen.getByRole("button", { name: t("system.restart.label") }),
    ).toHaveProperty("disabled", false);
  });
});
