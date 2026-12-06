import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { ApiError, api } from "../../../lib/api";
import "../../../ui/select.testutil";
import { TimezoneRow } from "./TimezoneRow";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

function serve(value: string) {
  vi.spyOn(api, "timezones").mockResolvedValue({
    host: "Asia/Tokyo",
    names: ["America/New_York", "Asia/Taipei", "Asia/Tokyo", "UTC"],
  });
  vi.spyOn(api, "getSetting").mockResolvedValue({ value, source: "builtin" });
}

describe("TimezoneRow", () => {
  // FR-set-14
  it("starts_on_the_host_zone_and_typing_narrows_the_list", async () => {
    serve("");
    const put = vi
      .spyOn(api, "putSetting")
      .mockResolvedValue({ value: "Asia/Taipei", source: "system" });
    render(<TimezoneRow />);
    const button = await screen.findByRole("button", { name: "時區" });
    expect(button.textContent).toContain("跟主機（Asia/Tokyo）");
    fireEvent.click(button);
    const box = screen.getByRole("searchbox", { name: "打字篩選" });
    fireEvent.change(box, { target: { value: "taip" } });
    expect(screen.getAllByRole("option").map((o) => o.textContent)).toEqual([
      "Asia/Taipei",
    ]);
    fireEvent.keyDown(box, { key: "Enter" });
    await waitFor(() =>
      expect(put).toHaveBeenCalledWith("system.timezone", "Asia/Taipei"),
    );
    expect(button.textContent).toContain("Asia/Taipei");
  });

  // FR-set-14
  it("a_refused_zone_goes_back_to_the_one_before", async () => {
    serve("UTC");
    vi.spyOn(api, "putSetting").mockRejectedValue(
      new ApiError(400, "沒有這個時區，請從清單選"),
    );
    render(<TimezoneRow />);
    const button = await screen.findByRole("button", { name: "時區" });
    fireEvent.click(button);
    fireEvent.click(screen.getByRole("option", { name: "Asia/Tokyo" }));
    await waitFor(() => expect(button.textContent).toContain("UTC"));
  });
});
