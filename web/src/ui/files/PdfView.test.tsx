import { cleanup, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { t } from "../../i18n";
import { PdfView } from "./PdfView";

const rendered: unknown[] = [];
const page = {
  getViewport: ({ scale }: { scale: number }) => ({
    width: 100 * scale,
    height: 140 * scale,
  }),
  render: (a: unknown) => {
    rendered.push(a);
    return { promise: Promise.resolve() };
  },
};
const destroy = vi.fn();
const getDocument = vi.fn(() => ({
  promise: Promise.resolve({ numPages: 3, getPage: async () => page }),
  destroy,
}));
vi.mock("pdfjs-dist", () => ({ getDocument, GlobalWorkerOptions: {} }));
vi.mock("pdfjs-dist/build/pdf.worker.min.mjs?url", () => ({
  default: "/assets/worker.js",
}));

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  rendered.length = 0;
  destroy.mockClear();
});

describe("PdfView", () => {
  // FR-out-6
  it("draws_every_page_on_its_own_canvas_and_lets_go_of_the_file", async () => {
    vi.stubGlobal(
      "fetch",
      vi.fn(async () => ({
        ok: true,
        arrayBuffer: async () => new ArrayBuffer(4),
      })),
    );
    const { container, unmount } = render(<PdfView url="/a.pdf" />);
    await waitFor(() => expect(rendered).toHaveLength(3));
    expect(container.querySelectorAll("canvas.fp-pdf-page")).toHaveLength(3);
    expect(
      container.querySelectorAll(
        `canvas[aria-label="${t("outputs.preview.slide", { n: 3 })}"]`,
      ),
    ).toHaveLength(1);
    unmount();
    expect(destroy).toHaveBeenCalled();
  });

  it("a_file_that_cannot_be_read_says_so", async () => {
    vi.stubGlobal(
      "fetch",
      vi.fn(async () => ({ ok: false })),
    );
    render(<PdfView url="/a.pdf" />);
    expect(await screen.findByText(t("outputs.preview.failed"))).toBeTruthy();
  });
});
