import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { t } from "../../i18n";
import { FilePreview, type Previewable } from "./FilePreview";

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const file = (name: string, mime: string): Previewable => ({
  name,
  mime,
  kind: "doc",
  bytes: 100,
  viewUrl: `/api/files/${name}/content?view=1`,
  downloadUrl: `/api/files/${name}/content?download=1`,
});

function serve(body: string) {
  vi.stubGlobal(
    "fetch",
    vi.fn(async () => ({ ok: true, text: async () => body })),
  );
}

describe("more formats in the preview", () => {
  // FR-out-6
  it("an_svg_is_an_img_and_its_source_is_behind_the_switch", async () => {
    serve("<svg><script>alert(1)</script></svg>");
    const { container } = render(
      <FilePreview file={file("a.svg", "image/svg+xml")} onClose={() => {}} />,
    );
    const img = container.querySelector("img");
    expect(img?.getAttribute("src")).toBe("/api/files/a.svg/content?view=1");
    // nothing but an <img> draws it: no iframe, object or inline svg
    expect(container.querySelector("iframe, object, embed")).toBeNull();
    fireEvent.click(
      screen.getByRole("button", { name: t("ui.md.viewSource") }),
    );
    await waitFor(() => expect(screen.getByText(/alert/)).toBeTruthy());
  });

  it("a_film_the_browser_cannot_play_says_to_download", () => {
    const { container } = render(
      <FilePreview
        file={file("a.mov", "video/quicktime")}
        onClose={() => {}}
      />,
    );
    const video = container.querySelector("video");
    expect(video).toBeTruthy();
    if (video) fireEvent.error(video);
    expect(screen.getByText(t("outputs.preview.none"))).toBeTruthy();
    expect(screen.getByText(t("outputs.download"))).toBeTruthy();
  });

  it("a_diff_is_coloured_as_a_diff", async () => {
    serve("--- a\n+++ b\n+x");
    const { container } = render(
      <FilePreview file={file("p.patch", "text/x-diff")} onClose={() => {}} />,
    );
    await waitFor(() =>
      expect(container.querySelector(".md-code-lang")?.textContent).toBe(
        "diff",
      ),
    );
  });

  it("a_mermaid_file_is_drawn_with_the_diagram_viewer", async () => {
    serve("graph TD; A-->B");
    const { container } = render(
      <FilePreview
        file={file("g.mmd", "text/vnd.mermaid")}
        onClose={() => {}}
      />,
    );
    await waitFor(() =>
      expect(container.querySelector("figure.md-diagram")).toBeTruthy(),
    );
  });
});
