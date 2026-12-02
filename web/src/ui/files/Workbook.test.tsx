import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { previewKind } from "./FilePreview";
import { sheetUrl, Workbook } from "./Workbook";

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const sheet = (n: number, extra = {}) => ({
  sheets: ["Sales", "Notes"],
  sheet: n,
  rows: n === 0 ? [["item"], ["apple"]] : [["hello"]],
  total_rows: n === 0 ? 2 : 1,
  total_cols: 1,
  max_rows: 500,
  max_cols: 50,
  ...extra,
});

describe("workbook preview", () => {
  it("knows_excel_files_by_media_type", () => {
    expect(
      previewKind(
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
      ),
    ).toBe("workbook");
    expect(previewKind("application/vnd.ms-excel")).toBe("workbook");
    expect(previewKind("text/csv")).toBe("table");
  });

  it("builds_the_sheet_address", () => {
    expect(sheetUrl("/api/files/x/content?view=1", 2)).toBe(
      "/api/files/x/content?view=1&table=1&sheet=2",
    );
  });

  it("shows_a_table_with_tabs_and_switches_sheets", async () => {
    const fetcher = vi.fn(async (u: string) => ({
      ok: true,
      json: async () => sheet(u.endsWith("sheet=1") ? 1 : 0),
    }));
    vi.stubGlobal("fetch", fetcher);
    render(<Workbook url="/api/files/x/content" />);
    expect(await screen.findByText("apple")).toBeTruthy();
    fireEvent.click(screen.getByLabelText("Notes"));
    expect(await screen.findByText("hello")).toBeTruthy();
    expect(screen.queryByText(/Download the file|要看全部請下載/)).toBeNull();
  });

  it("says_when_a_big_sheet_was_cut", async () => {
    vi.stubGlobal(
      "fetch",
      vi.fn(async () => ({
        ok: true,
        json: async () => sheet(0, { total_rows: 700, total_cols: 60 }),
      })),
    );
    render(<Workbook url="/api/files/x/content" />);
    await waitFor(() => expect(screen.getByText(/700/)).toBeTruthy());
  });
});
