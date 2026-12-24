import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { t } from "../../../i18n";
import { fakeApi, reply } from "../../../lib/fakeApi.testutil";
import { currentToasts, resetToasts } from "../../../ui/toastStore";
import { BackupCard } from "./BackupCard";

afterEach(cleanup);

const today = new Date();
today.setHours(4, 0, 0, 0);

function settings(): Record<string, unknown> {
  return {
    "GET /settings/:key": (_b: unknown, p: Record<string, string>) => ({
      value: { "backup.auto": true, "backup.time": "04:00", "backup.dir": "" }[
        p.key
      ],
      source: "default",
    }),
    "PUT /settings/:key": (b: unknown) => b,
  };
}

const list = (last: unknown) => ({
  items: [
    { name: "anybot-a.db", at_ms: today.getTime(), bytes: 2048, weekly: false },
  ],
  running: false,
  last,
  dir: "/data/backups",
  default_dir: "/data/backups",
});

describe("BackupCard", () => {
  it("a_switch_that_could_not_be_saved_goes_back_and_moves_when_the_retry_works", async () => {
    const api = fakeApi({
      ...settings(),
      "GET /backups": list(null),
      "PUT /settings/:key": () => reply(500, { error: "disk is full" }),
    });
    render(<BackupCard />);
    const it = await screen.findByRole("switch", { name: t("backup.auto") });
    const on = () => it.getAttribute("aria-checked");
    await waitFor(() => expect(on()).toBe("true"));
    fireEvent.click(it);
    expect(on()).toBe("false");
    await waitFor(() =>
      expect(currentToasts()[0]?.text).toContain("disk is full"),
    );
    expect(on()).toBe("true");
    api.on("PUT /settings/:key", (b: unknown) => b);
    act(() => currentToasts()[0]?.retry?.());
    await waitFor(() => expect(currentToasts()[0]?.kind).toBe("saved"));
    expect(on()).toBe("false");
    resetToasts();
  });

  // FR-set-22, FR-set-23
  it("shows_the_last_backup_with_a_download_and_backs_up_now", async () => {
    const api = fakeApi({
      ...settings(),
      "GET /backups": list({
        ok: true,
        at_ms: today.getTime(),
        detail: { name: "anybot-a.db", auto: true },
      }),
      "POST /backups": { running: true },
    });
    render(<BackupCard />);
    const last = await screen.findByTestId("backup-last");
    expect(last.textContent).toContain("上次 今天 04:00");
    const link = screen.getByRole("link", { name: t("backup.download") });
    expect(link.getAttribute("href")).toBe("/api/backups/file/anybot-a.db");
    expect(
      screen.getByRole("switch", { name: t("backup.auto") }),
    ).toHaveProperty("ariaChecked", "true");
    fireEvent.click(screen.getByRole("button", { name: t("backup.now") }));
    await waitFor(() => expect(api.called("POST /backups")).toHaveLength(1));
    fireEvent.click(screen.getByRole("switch", { name: t("backup.auto") }));
    await waitFor(() =>
      expect(api.called("PUT /settings/:key")[0]?.body).toEqual({
        value: false,
      }),
    );
  });

  // FR-set-23: a large database takes seconds: started, shown while it goes on, then over
  it("says_it_is_backing_up_until_the_server_says_it_is_done", async () => {
    const api = fakeApi({
      ...settings(),
      "GET /backups": { ...list(null), running: true },
    });
    render(<BackupCard />);
    const going = await screen.findByRole("button", {
      name: t("backup.running"),
    });
    expect(going).toHaveProperty("disabled", true);
    api.on("GET /backups", list(null));
    const again = await screen.findByRole(
      "button",
      { name: t("backup.now") },
      { timeout: 3000 },
    );
    expect(again).toHaveProperty("disabled", false);
  });

  // FR-set-24: a restored database does not know the later backups: the newest file counts
  it("shows_the_newest_file_when_no_run_is_known", async () => {
    fakeApi({ ...settings(), "GET /backups": list(null) });
    render(<BackupCard />);
    expect((await screen.findByTestId("backup-last")).textContent).toContain(
      "上次 今天 04:00",
    );
  });

  // FR-set-22: a folder that could not be written is said in yellow
  it("says_when_the_chosen_folder_failed", async () => {
    fakeApi({
      ...settings(),
      "GET /backups": list({
        ok: true,
        at_ms: today.getTime(),
        detail: { name: "anybot-a.db", failed_dir: "/mnt/nas", why: "x" },
      }),
    });
    render(<BackupCard />);
    expect(
      await screen.findByText(t("backup.failedDir", { dir: "/mnt/nas" })),
    ).toBeTruthy();
  });

  it("saves_the_time_and_folder_and_opens_restore", async () => {
    const api = fakeApi({
      ...settings(),
      "GET /backups": { ...list(null), items: [] },
    });
    render(<BackupCard />);
    expect(await screen.findByText(t("backup.never"))).toBeTruthy();
    fireEvent.click(screen.getByText(t("backup.more")));
    const time = screen.getByLabelText(t("backup.time"));
    fireEvent.change(time, { target: { value: "23:30" } });
    fireEvent.blur(time);
    const dir = screen.getByLabelText(t("backup.dir"));
    fireEvent.change(dir, { target: { value: " /mnt/nas " } });
    fireEvent.blur(dir);
    await waitFor(() => {
      const sent = api.called("PUT /settings/:key").map((c) => c.body);
      expect(sent).toEqual([{ value: "23:30" }, { value: "/mnt/nas" }]);
    });
    fireEvent.click(screen.getByRole("button", { name: t("backup.restore") }));
    expect(
      screen.getByRole("dialog", { name: t("backup.dialog") }),
    ).toBeTruthy();
  });
});
