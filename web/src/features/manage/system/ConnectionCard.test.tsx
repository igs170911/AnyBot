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
import { resetToasts } from "../../../ui/toastStore";
import { ConnectionCard } from "./ConnectionCard";

afterEach(() => {
  cleanup();
  resetToasts();
});

function open() {
  render(<ConnectionCard />);
  fireEvent.click(
    screen.getByRole("button", { name: t("system.conn.change") }),
  );
  const dialog = screen.getByRole("dialog");
  fireEvent.change(screen.getByLabelText(t("system.conn.old")), {
    target: { value: "longenough" },
  });
  fireEvent.change(screen.getByLabelText(t("system.conn.new")), {
    target: { value: "brand-new-pass" },
  });
  return dialog;
}

describe("ConnectionCard password", () => {
  // FR-set-17
  it("changing_the_password_sends_old_and_new_and_closes", async () => {
    const api = fakeApi({ "POST /auth/password": { devices_logged_out: 2 } });
    const dialog = open();
    const confirm = dialog.querySelectorAll("button");
    fireEvent.click(confirm[confirm.length - 1] as HTMLButtonElement);
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    expect(api.called("POST /auth/password")[0]?.body).toEqual({
      old: "longenough",
      new: "brand-new-pass",
    });
  });

  // FR-set-17
  it("a_wrong_old_password_stays_open_with_the_reason", async () => {
    fakeApi({
      "POST /auth/password": () =>
        reply(401, { error: "x", code: "wrong_password", params: {} }),
    });
    const dialog = open();
    const confirm = dialog.querySelectorAll("button");
    fireEvent.click(confirm[confirm.length - 1] as HTMLButtonElement);
    await waitFor(() =>
      expect(dialog.querySelector(".ui-field-error")?.textContent).toBeTruthy(),
    );
    expect(screen.getByRole("dialog")).toBeTruthy();
  });
});
