import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { t } from "../../i18n";
import {
  FilePreview,
  isWorkbook,
  type Previewable,
  previewKind,
} from "./FilePreview";

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const file = (mime: string, over: Partial<Previewable> = {}): Previewable => ({
  name: "f.txt",
  mime,
  kind: "doc",
  bytes: 2048,
  viewUrl: "/api/files/x/content?view=1",
  downloadUrl: "/api/files/x/content?download=1",
  ...over,
});

function serve(body: string | null, ok = true) {
  const f = vi.fn(async () => ({ ok, text: async () => body ?? "" }));
  vi.stubGlobal("fetch", f);
  return f;
}

describe("previewKind", () => {
  it.each([
    ["image/png", "image"],
    ["image/svg+xml", "text"],
    ["application/pdf", "pdf"],
    ["audio/mpeg", "audio"],
    ["video/mp4", "video"],
    ["text/html", "html"],
    ["text/markdown", "markdown"],
    ["text/tab-separated-values", "table"],
    ["application/json", "text"],
    ["text/x-python", "text"],
    ["application/zip", "none"],
  ])("%s_is_shown_as_%s", (mime, kind) => {
    expect(previewKind(mime)).toBe(kind);
  });
  it("opendocument_sheets_are_workbooks", () => {
    expect(isWorkbook("application/vnd.oasis.opendocument.spreadsheet")).toBe(
      true,
    );
    expect(isWorkbook("application/pdf")).toBe(false);
  });
});

describe("FilePreview dialog", () => {
  // FR-out-5, FR-out-7
  it("shows_name_size_sha_and_a_download_link", () => {
    render(
      <FilePreview
        file={file("application/zip", { sha12: "abc123" })}
        onClose={() => {}}
      />,
    );
    const dlg = screen.getByRole("dialog", { name: "f.txt" });
    expect(dlg.textContent).toContain("2.0 KB");
    expect(dlg.textContent).toContain("SHA-256 abc123");
    const dl = screen.getByText(t("outputs.download")).closest("a");
    expect(dl?.getAttribute("href")).toBe("/api/files/x/content?download=1");
    expect(dl?.getAttribute("download")).toBe("f.txt");
    expect(screen.getByText(t("outputs.preview.none"))).toBeTruthy();
  });

  it("the_close_button_and_escape_both_close", () => {
    const onClose = vi.fn();
    render(<FilePreview file={file("application/zip")} onClose={onClose} />);
    fireEvent.click(screen.getByRole("button", { name: t("common.close") }));
    fireEvent.keyDown(window, { key: "Escape" });
    fireEvent.keyDown(window, { key: "a" });
    expect(onClose).toHaveBeenCalledTimes(2);
  });

  it("images_pdfs_audio_video_and_html_use_the_view_address", () => {
    const view = "/api/files/x/content?view=1";
    const { container, rerender } = render(
      <FilePreview file={file("image/png")} onClose={() => {}} />,
    );
    expect(container.querySelector("img")?.getAttribute("src")).toBe(view);
    rerender(<FilePreview file={file("application/pdf")} onClose={() => {}} />);
    expect(container.querySelector("iframe")?.getAttribute("src")).toBe(view);
    rerender(<FilePreview file={file("audio/mpeg")} onClose={() => {}} />);
    expect(container.querySelector("audio")?.getAttribute("src")).toBe(view);
    rerender(<FilePreview file={file("video/mp4")} onClose={() => {}} />);
    expect(container.querySelector("video")?.getAttribute("src")).toBe(view);
    rerender(<FilePreview file={file("text/html")} onClose={() => {}} />);
    const frame = container.querySelector("iframe");
    expect(frame?.getAttribute("sandbox")).toBe("");
  });

  it("text_shows_loading_then_the_code", async () => {
    const f = serve("print('hi')");
    render(
      <FilePreview
        file={file("text/plain", { name: "a.py" })}
        onClose={() => {}}
      />,
    );
    expect(screen.getByText(t("outputs.preview.loading"))).toBeTruthy();
    await waitFor(() => expect(screen.getByText(/print/)).toBeTruthy());
    expect(f).toHaveBeenCalledWith("/api/files/x/content?view=1", {
      credentials: "same-origin",
    });
  });

  it("a_failed_or_refused_read_says_it_could_not_be_read", async () => {
    serve(null, false);
    render(<FilePreview file={file("text/plain")} onClose={() => {}} />);
    expect(await screen.findByText(t("outputs.preview.failed"))).toBeTruthy();
    cleanup();
    vi.stubGlobal("fetch", vi.fn().mockRejectedValue(new Error("x")));
    render(<FilePreview file={file("text/plain")} onClose={() => {}} />);
    expect(await screen.findByText(t("outputs.preview.failed"))).toBeTruthy();
  });

  it("long_text_is_cut_at_the_limit", async () => {
    serve("a".repeat(250_000));
    const { container } = render(
      <FilePreview file={file("text/plain")} onClose={() => {}} />,
    );
    await waitFor(() => expect(container.querySelector("pre")).toBeTruthy());
    expect(container.querySelector("pre")?.textContent?.length).toBe(200_000);
  });

  it("markdown_is_rendered_and_csv_becomes_a_table", async () => {
    serve("# 標題");
    const md = render(
      <FilePreview file={file("text/markdown")} onClose={() => {}} />,
    );
    expect((await screen.findByRole("heading", { name: "標題" })).tagName).toBe(
      "H1",
    );
    md.unmount();
    serve("a,b\n1,2");
    render(<FilePreview file={file("text/csv")} onClose={() => {}} />);
    expect(await screen.findByText("b")).toBeTruthy();
    expect(screen.getByText("2")).toBeTruthy();
  });

  it("a_workbook_is_read_by_the_server", async () => {
    const f = vi.fn(async () => ({
      ok: true,
      json: async () => ({
        sheets: ["S1"],
        sheet: 0,
        rows: [["cell"]],
        total_rows: 1,
        total_cols: 1,
        max_rows: 500,
        max_cols: 50,
      }),
    }));
    vi.stubGlobal("fetch", f);
    render(
      <FilePreview
        file={file("application/vnd.ms-excel")}
        onClose={() => {}}
      />,
    );
    expect(await screen.findByText("cell")).toBeTruthy();
  });
});
