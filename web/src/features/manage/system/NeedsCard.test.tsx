import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { ApiError, api, type NeedsReport } from "../../../lib/api";
import * as clipboard from "../../../lib/clipboard";
import { NeedsCard } from "./NeedsCard";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const lacking: NeedsReport = {
  manager: "apt-get",
  items: [
    { id: "browser", state: "ok", at: "/usr/bin/chromium" },
    { id: "libreoffice", state: "missing" },
    { id: "python", state: "old", version: "3.8.10" },
  ],
};
const allHere: NeedsReport = {
  manager: "apt-get",
  items: lacking.items.map((i) => ({ ...i, state: "ok" })),
};

describe("NeedsCard", () => {
  // FR-set-34
  it("lists_every_need_with_its_state_and_why_it_matters", async () => {
    vi.spyOn(api, "needs").mockResolvedValue({
      needs: lacking,
      ask_password: true,
    });
    render(<NeedsCard />);
    expect(await screen.findByText("LibreOffice")).toBeTruthy();
    expect(screen.getByText("有")).toBeTruthy();
    expect(screen.getByText("沒有")).toBeTruthy();
    expect(screen.getByText("太舊（3.8.10）")).toBeTruthy();
    expect(
      screen.getByText("沒有的話 PowerPoint 和舊 Office 只列出每頁的字"),
    ).toBeTruthy();
    expect(screen.queryByText("沒有的話 Bot 不能用瀏覽器")).toBeNull();
    expect(screen.getByRole("button", { name: "安裝" })).toBeTruthy();
  });

  // FR-set-33
  it("installing_shows_what_is_left_and_the_command_to_copy", async () => {
    vi.spyOn(api, "needs").mockResolvedValue({
      needs: lacking,
      ask_password: false,
    });
    const install = vi.spyOn(api, "installNeeds").mockResolvedValue({
      ok: false,
      command: "sudo sh -c 'apt-get install -y libreoffice-impress'",
      failed: null,
      needs: lacking,
    });
    const copy = vi.spyOn(clipboard, "copyText").mockResolvedValue(true);
    render(<NeedsCard />);
    fireEvent.click(await screen.findByRole("button", { name: "安裝" }));
    expect(install).toHaveBeenCalled();
    const box = await screen.findByTestId("needs-command");
    expect(box.textContent).toContain("apt-get install -y libreoffice-impress");
    fireEvent.click(screen.getByRole("button", { name: "複製" }));
    await screen.findByText("已複製");
    expect(copy).toHaveBeenCalledWith(
      "sudo sh -c 'apt-get install -y libreoffice-impress'",
    );
  });

  // FR-set-34
  it("when_all_is_here_there_is_no_install_and_a_failure_can_be_retried", async () => {
    vi.spyOn(api, "needs").mockResolvedValue({
      needs: lacking,
      ask_password: true,
    });
    const install = vi
      .spyOn(api, "installNeeds")
      .mockResolvedValueOnce({
        ok: false,
        command: null,
        failed: "installing system packages failed",
        needs: lacking,
      })
      .mockRejectedValueOnce(new ApiError(409, "正在安裝，等這次裝完再按"))
      .mockResolvedValueOnce({
        ok: true,
        command: null,
        failed: null,
        needs: allHere,
      });
    render(<NeedsCard />);
    fireEvent.click(await screen.findByRole("button", { name: "安裝" }));
    expect(
      await screen.findByText("沒裝成：installing system packages failed"),
    ).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "重試" }));
    expect(
      await screen.findByText("沒裝成：正在安裝，等這次裝完再按"),
    ).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "重試" }));
    expect(await screen.findByText("需要的東西都有了")).toBeTruthy();
    expect(screen.queryByRole("button", { name: "安裝" })).toBeNull();
    expect(install).toHaveBeenCalledTimes(3);
  });

  // FR-set-33
  it("system_packages_are_installed_with_this_computers_password_typed_on_the_page", async () => {
    vi.spyOn(api, "needs").mockResolvedValue({
      needs: lacking,
      ask_password: false,
    });
    const command = "sudo sh -c 'apt-get install -y libreoffice-impress'";
    const install = vi
      .spyOn(api, "installNeeds")
      .mockResolvedValueOnce({
        ok: false,
        needs_password: true,
        command,
        failed: null,
        needs: lacking,
      })
      .mockRejectedValueOnce(new ApiError(400, "密碼不對"))
      .mockResolvedValueOnce({
        ok: true,
        needs_password: false,
        command: null,
        failed: null,
        needs: allHere,
      });
    render(<NeedsCard />);
    fireEvent.click(await screen.findByRole("button", { name: "安裝" }));
    const form = await screen.findByTestId("needs-password");
    // the command to copy stays there for whoever would rather use a terminal
    expect(screen.getByTestId("needs-command").textContent).toContain(command);
    const box = within(form).getByLabelText("這台電腦的登入密碼");
    fireEvent.change(box, { target: { value: "nope" } });
    fireEvent.click(within(form).getByRole("button", { name: "安裝" }));
    expect(await screen.findByText("密碼不對")).toBeTruthy();
    expect(install).toHaveBeenLastCalledWith("nope");
    // the password is not kept in the box after a try
    expect((box as HTMLInputElement).value).toBe("");
    fireEvent.change(box, { target: { value: "right" } });
    fireEvent.click(within(form).getByRole("button", { name: "安裝" }));
    expect(await screen.findByText("需要的東西都有了")).toBeTruthy();
    expect(install).toHaveBeenLastCalledWith("right");
    expect(screen.queryByTestId("needs-password")).toBeNull();
  });

  it("a_failed_load_offers_to_retry", async () => {
    const needs = vi
      .spyOn(api, "needs")
      .mockRejectedValueOnce(new Error("down"))
      .mockResolvedValueOnce({ needs: allHere, ask_password: false });
    render(<NeedsCard />);
    fireEvent.click(await screen.findByRole("button", { name: "重試" }));
    await waitFor(() => expect(needs).toHaveBeenCalledTimes(2));
    expect(await screen.findByText("需要的東西都有了")).toBeTruthy();
  });

  // FR-br-1
  it("a_missing_browser_offers_the_download_and_pressing_it_calls_the_api", async () => {
    const noBrowser: NeedsReport = {
      items: [{ id: "browser", state: "missing" }],
    };
    vi.spyOn(api, "needs").mockResolvedValue({
      needs: noBrowser,
      ask_password: false,
      chromium_mb: 209,
    });
    const get = vi.spyOn(api, "installChromium").mockResolvedValue({
      needs: { items: [{ id: "browser", state: "ok" }] },
    });
    render(<NeedsCard />);
    fireEvent.click(
      await screen.findByRole("button", { name: "下載 Chromium（約 209 MB）" }),
    );
    await waitFor(() => expect(get).toHaveBeenCalledTimes(1));
    await waitFor(() =>
      expect(screen.queryByTestId("download-chromium")).toBeNull(),
    );
  });

  // FR-br-1
  it("no_download_button_without_a_pinned_download_or_when_the_browser_is_here", async () => {
    const noBrowser: NeedsReport = {
      items: [{ id: "browser", state: "missing" }],
    };
    vi.spyOn(api, "needs").mockResolvedValue({
      needs: noBrowser,
      ask_password: false,
      chromium_mb: null,
    });
    render(<NeedsCard />);
    await screen.findByText("沒有");
    expect(screen.queryByTestId("download-chromium")).toBeNull();
    cleanup();
    vi.spyOn(api, "needs").mockResolvedValue({
      needs: allHere,
      ask_password: false,
      chromium_mb: 209,
    });
    render(<NeedsCard />);
    await screen.findAllByText("有");
    expect(screen.queryByTestId("download-chromium")).toBeNull();
  });
});
