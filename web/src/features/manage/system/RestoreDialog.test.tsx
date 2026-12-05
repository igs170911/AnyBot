import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { t } from "../../../i18n";
import { fakeApi, reply } from "../../../lib/fakeApi.testutil";
import { RestoreDialog } from "./RestoreDialog";

afterEach(cleanup);

const day = (d: number) => new Date(2026, 10, d, 4).getTime();
const items = [
  { name: "a.db", at_ms: day(29), bytes: 80 * 1024 * 1024, weekly: false },
  { name: "b.db", at_ms: day(24), bytes: 76 * 1024 * 1024, weekly: true },
];

function confirmButton() {
  const buttons = screen.getByRole("dialog").querySelectorAll("button");
  return buttons[buttons.length - 1] as HTMLButtonElement;
}

describe("RestoreDialog", () => {
  // FR-set-24: pick a day, read the cost, restore, then wait for the restart
  it("restores_the_picked_day_and_comes_back", async () => {
    const reload = vi.fn();
    const api = fakeApi({
      "POST /backups/restore": { restarting: true },
      "GET /auth/state": { password_set: true, logged_in: true },
    });
    render(<RestoreDialog items={items} onClose={() => {}} reload={reload} />);
    expect(screen.getByRole("radio", { name: /11\/29 04:00/ })).toHaveProperty(
      "ariaChecked",
      "true",
    );
    fireEvent.click(screen.getByRole("radio", { name: /11\/24（週）/ }));
    expect(screen.getByRole("note").textContent).toContain(
      "會回到 11/24（週） 的狀態",
    );
    fireEvent.click(confirmButton());
    await waitFor(() =>
      expect(api.called("POST /backups/restore")[0]?.body).toEqual({
        name: "b.db",
      }),
    );
    await waitFor(() => expect(reload).toHaveBeenCalled(), { timeout: 3000 });
  });

  // FR-set-24: another computer's backup asks for the recovery key
  it("asks_for_the_recovery_key_of_another_computer", async () => {
    let sent = 0;
    const api = fakeApi({
      "POST /backups/upload": {
        name: "upload",
        at_ms: day(20),
        bytes: 10,
        weekly: false,
      },
      "POST /backups/restore": (b: unknown) => {
        sent += 1;
        return (b as { words?: string }).words
          ? reply(400, {
              error: "還原金鑰不對，秘密解不開",
              code: "restore_wrong_key",
            })
          : reply(409, { error: "x", code: "restore_need_key" });
      },
    });
    render(<RestoreDialog items={[]} onClose={() => {}} reload={() => {}} />);
    expect(screen.getByText(t("backup.empty"))).toBeTruthy();
    const input = screen.getByTestId("restore-file") as HTMLInputElement;
    fireEvent.change(input, {
      target: { files: [new File(["x"], "a.db")] },
    });
    expect(
      await screen.findByRole("radio", { name: /上傳的檔案/ }),
    ).toBeTruthy();
    fireEvent.click(confirmButton());
    const words = await screen.findByLabelText(t("backup.words"));
    expect(confirmButton().disabled).toBe(true);
    fireEvent.change(words, { target: { value: "abandon ability" } });
    fireEvent.click(confirmButton());
    await waitFor(() => expect(sent).toBe(2));
    expect(api.called("POST /backups/restore")[1]?.body).toEqual({
      name: "upload",
      words: "abandon ability",
    });
    expect((await screen.findByRole("alert")).textContent).toContain(
      "還原金鑰不對",
    );
  });
});
