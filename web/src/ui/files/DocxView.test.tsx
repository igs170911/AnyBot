import { cleanup, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { t } from "../../i18n";
import { DocxView } from "./DocxView";

const renderAsync = vi.fn(async (_data: ArrayBuffer, box: HTMLElement) => {
  box.textContent = "drawn";
});
vi.mock("docx-preview", () => ({ renderAsync }));

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  renderAsync.mockClear();
});

describe("DocxView", () => {
  // FR-out-6
  it("hands_the_bytes_to_docx_preview_and_shows_what_it_drew", async () => {
    const bytes = new Uint8Array([80, 75, 3, 4]).buffer;
    vi.stubGlobal(
      "fetch",
      vi.fn(async () => ({ ok: true, arrayBuffer: async () => bytes })),
    );
    const { container } = render(<DocxView url="/a.docx" />);
    expect(screen.getByText(t("outputs.preview.loading"))).toBeTruthy();
    await waitFor(() =>
      expect(container.querySelector(".fp-docx")?.textContent).toBe("drawn"),
    );
    expect(renderAsync.mock.calls[0]?.[0]).toBe(bytes);
    expect(container.querySelector(".fp-docx")?.hasAttribute("hidden")).toBe(
      false,
    );
  });

  it("a_file_that_cannot_be_read_or_drawn_says_so", async () => {
    vi.stubGlobal(
      "fetch",
      vi.fn(async () => ({ ok: false })),
    );
    render(<DocxView url="/a.docx" />);
    expect(await screen.findByText(t("outputs.preview.failed"))).toBeTruthy();
    cleanup();
    vi.stubGlobal(
      "fetch",
      vi.fn(async () => ({
        ok: true,
        arrayBuffer: async () => new ArrayBuffer(1),
      })),
    );
    renderAsync.mockRejectedValueOnce(new Error("bad zip"));
    render(<DocxView url="/b.docx" />);
    expect(await screen.findByText(t("outputs.preview.failed"))).toBeTruthy();
  });
});
