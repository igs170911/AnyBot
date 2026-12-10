import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { t } from "../../i18n";
import { fakeApi } from "../../lib/fakeApi.testutil";
import { DISK_POLL_MS, DiskBanner } from "./DiskBanner";

beforeEach(() => vi.useFakeTimers());
afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

// the 磁碟滿了 exception of wiki 11
it("shows the red bar while the disk is full and drops it once writes work again", async () => {
  const state = { full: true };
  fakeApi({ "GET /system/disk": () => state });
  render(<DiskBanner />);
  await act(async () => {
    await vi.advanceTimersByTimeAsync(1);
  });
  expect(screen.getByRole("alert").textContent).toBe(t("shell.diskFull"));
  state.full = false;
  await act(async () => {
    await vi.advanceTimersByTimeAsync(DISK_POLL_MS);
  });
  expect(screen.queryByRole("alert")).toBeNull();
});

it("shows nothing when the disk is fine or the server cannot be asked", async () => {
  fakeApi({});
  render(<DiskBanner />);
  await act(async () => {
    await vi.advanceTimersByTimeAsync(1);
  });
  expect(screen.queryByRole("alert")).toBeNull();
});
