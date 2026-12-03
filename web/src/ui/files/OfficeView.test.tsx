import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { t } from "../../i18n";
import { OfficeView, officeUrl } from "./OfficeView";

vi.mock("./PdfView", () => ({
  PdfView: ({ url }: { url: string }) => (
    <div data-testid="pdf" data-url={url} />
  ),
}));

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

function answer(body: unknown, ok = true) {
  const f = vi.fn(async () => ({ ok, json: async () => body }));
  vi.stubGlobal("fetch", f);
  return f;
}

describe("OfficeView", () => {
  // FR-out-6
  it("a_converted_file_is_shown_as_the_pdf", async () => {
    const f = answer({ pdf: true });
    render(<OfficeView url="/f/x?view=1" />);
    expect((await screen.findByTestId("pdf")).dataset.url).toBe(
      "/f/x?view=1&office=pdf",
    );
    expect(f).toHaveBeenCalledWith("/f/x?view=1&office=1", {
      credentials: "same-origin",
    });
  });

  // FR-out-6
  it("without_a_converter_the_pages_are_listed_with_a_note", async () => {
    answer({
      pdf: false,
      reason: "no_converter",
      slides: [
        { title: "Intro", lines: ["one", "two"] },
        { title: "", lines: [] },
      ],
    });
    render(<OfficeView url="/f/x" />);
    expect(await screen.findByText("Intro")).toBeTruthy();
    expect(screen.getByText("two")).toBeTruthy();
    expect(screen.getByText(t("outputs.preview.officeText"))).toBeTruthy();
    expect(screen.getByText(t("outputs.preview.untitled"))).toBeTruthy();
    expect(screen.getByText(t("outputs.preview.slide", { n: 2 }))).toBeTruthy();
  });

  it("nothing_to_list_or_a_failed_read_says_so", async () => {
    answer({ pdf: false, reason: "no_converter", slides: null });
    render(<OfficeView url="/f/x" />);
    expect(await screen.findByText(t("outputs.preview.none"))).toBeTruthy();
    cleanup();
    answer(null, false);
    render(<OfficeView url="/f/x" />);
    expect(await screen.findByText(t("outputs.preview.failed"))).toBeTruthy();
  });

  it("builds_its_addresses_with_the_right_separator", () => {
    expect(officeUrl("/a", "1")).toBe("/a?office=1");
    expect(officeUrl("/a?view=1", "pdf")).toBe("/a?view=1&office=pdf");
  });
});
