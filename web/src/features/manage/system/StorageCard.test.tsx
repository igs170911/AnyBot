import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { api } from "../../../lib/api";
import { StorageCard } from "./StorageCard";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

describe("StorageCard", () => {
  it("only_the_log_files_row_has_a_download_link", async () => {
    vi.spyOn(api, "storage").mockResolvedValue({
      path: "/data",
      total: 3000,
      parts: [
        { id: "files", bytes: 1000 },
        { id: "logs", bytes: 2000 },
      ],
    });
    render(<StorageCard />);
    const link = await screen.findByRole("link", { name: "下載" });
    expect(link.getAttribute("href")).toBe("/api/system/logs");
    expect(link.closest("[data-part]")?.getAttribute("data-part")).toBe("logs");
    expect(screen.getAllByRole("link")).toHaveLength(1);
  });
});
