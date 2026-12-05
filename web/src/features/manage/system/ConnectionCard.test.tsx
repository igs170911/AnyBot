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

const SAVED: Record<string, unknown> = {
  "server.port": 7700,
  "server.bind": "0.0.0.0",
};

function routes(extra: Record<string, unknown> = {}) {
  return {
    "GET /settings/:key": (_b: unknown, p: Record<string, string>) => ({
      value: SAVED[p.key ?? ""],
      source: "db",
    }),
    "PUT /settings/:key": { value: 1, source: "db" },
    "GET /system/runtime": {
      version: "0.1.0",
      uptime_secs: 5,
      bind: "0.0.0.0",
      port: 7700,
    },
    ...extra,
  };
}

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
    const api = fakeApi(
      routes({ "POST /auth/password": { devices_logged_out: 2 } }),
    );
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
    fakeApi(
      routes({
        "POST /auth/password": () =>
          reply(401, { error: "x", code: "wrong_password", params: {} }),
      }),
    );
    const dialog = open();
    const confirm = dialog.querySelectorAll("button");
    fireEvent.click(confirm[confirm.length - 1] as HTMLButtonElement);
    await waitFor(() =>
      expect(dialog.querySelector(".ui-field-error")?.textContent).toBeTruthy(),
    );
    expect(screen.getByRole("dialog")).toBeTruthy();
  });
});

describe("ConnectionCard port and address", () => {
  // FR-set-18
  it("a_new_port_is_saved_and_waits_for_a_restart", async () => {
    const api = fakeApi(routes());
    render(<ConnectionCard />);
    const field = await screen.findByLabelText(t("system.conn.port"));
    fireEvent.change(field, { target: { value: "7710" } });
    fireEvent.blur(field);
    await waitFor(() =>
      expect(api.called("PUT /settings/:key")[0]).toMatchObject({
        path: "/settings/server.port",
        body: { value: 7710 },
      }),
    );
    expect(
      await screen.findByText(
        t("system.conn.laterPort", { now: 7700, next: 7710 }),
      ),
    ).toBeTruthy();
  });

  // FR-set-5
  it("a_port_out_of_range_is_refused_with_the_reason_beside_it", async () => {
    fakeApi(
      routes({
        "PUT /settings/:key": () =>
          reply(400, {
            error: "x",
            code: "setting_range",
            params: { min: "1024", max: "65535" },
          }),
      }),
    );
    render(<ConnectionCard />);
    const field = await screen.findByLabelText(t("system.conn.port"));
    fireEvent.change(field, { target: { value: "80" } });
    fireEvent.keyDown(field, { key: "Enter" });
    await waitFor(() =>
      expect(document.querySelector(".ui-field-error")?.textContent).toContain(
        "1024",
      ),
    );
  });

  // FR-set-18
  it("only_this_computer_saves_the_local_address", async () => {
    const api = fakeApi(routes());
    render(<ConnectionCard />);
    fireEvent.click(await screen.findByLabelText(t("system.conn.local")));
    await waitFor(() =>
      expect(api.called("PUT /settings/:key")[0]).toMatchObject({
        path: "/settings/server.bind",
        body: { value: "127.0.0.1" },
      }),
    );
    expect(await screen.findByText(t("system.conn.later"))).toBeTruthy();
  });
});
