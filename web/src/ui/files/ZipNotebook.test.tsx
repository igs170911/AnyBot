import { cleanup, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { t } from "../../i18n";
import { NotebookView } from "./NotebookView";
import { parseNotebook } from "./notebook";
import { ZipView, zipUrl } from "./ZipView";

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const NB = JSON.stringify({
  cells: [
    { cell_type: "markdown", source: ["# Title\n", "text"] },
    {
      cell_type: "code",
      source: "print(1)",
      outputs: [
        { output_type: "stream", text: ["1\n"] },
        { output_type: "display_data", data: { "image/png": "AAAA\n" } },
        { output_type: "error", traceback: ["\u001b[31mBoom\u001b[0m"] },
        { output_type: "execute_result", data: { "text/html": "<b>x</b>" } },
      ],
    },
    { cell_type: "raw", source: "ignored" },
  ],
  metadata: { language_info: { name: "julia" } },
});

describe("notebook", () => {
  // FR-out-6
  it("parses_cells_in_order_with_text_and_picture_outputs", () => {
    const nb = parseNotebook(NB);
    expect(nb?.lang).toBe("julia");
    expect(nb?.cells).toHaveLength(2);
    expect(nb?.cells[0]).toEqual({ kind: "markdown", text: "# Title\ntext" });
    const code = nb?.cells[1];
    expect(code?.kind === "code" && code.outputs).toEqual([
      { kind: "text", text: "1\n" },
      { kind: "image", src: "data:image/png;base64,AAAA" },
      { kind: "text", text: "Boom" },
    ]);
  });

  it("anything_else_is_not_a_notebook", () => {
    expect(parseNotebook("nope")).toBeNull();
    expect(parseNotebook('{"a":1}')).toBeNull();
    expect(parseNotebook("null")).toBeNull();
  });

  it("the_view_shows_markdown_code_and_outputs", async () => {
    vi.stubGlobal(
      "fetch",
      vi.fn(async () => ({ ok: true, text: async () => NB })),
    );
    const { container } = render(<NotebookView url="/n.ipynb" />);
    expect(await screen.findByRole("heading", { name: "Title" })).toBeTruthy();
    expect(container.querySelector("img")?.getAttribute("src")).toContain(
      "data:image/png;base64,",
    );
    expect(container.querySelector(".fp-nb-out")?.textContent).toBe("1\n");
  });

  it("an_unreadable_file_and_an_empty_notebook_say_so", async () => {
    vi.stubGlobal(
      "fetch",
      vi.fn(async () => ({ ok: true, text: async () => "garbage" })),
    );
    render(<NotebookView url="/n" />);
    expect(await screen.findByText(t("outputs.preview.failed"))).toBeTruthy();
    cleanup();
    vi.stubGlobal(
      "fetch",
      vi.fn(async () => ({ ok: true, text: async () => '{"cells":[]}' })),
    );
    render(<NotebookView url="/n" />);
    expect(
      await screen.findByText(t("outputs.preview.notebookEmpty")),
    ).toBeTruthy();
  });
});

describe("ZipView", () => {
  // FR-out-6
  it("lists_names_and_sizes_and_the_total", async () => {
    const f = vi.fn(async () => ({
      ok: true,
      json: async () => ({
        entries: [
          { name: "a.txt", size: 2048, dir: false },
          { name: "d/", size: 0, dir: true },
        ],
        total: 2,
        size: 2048,
      }),
    }));
    vi.stubGlobal("fetch", f);
    render(<ZipView url="/z?view=1" />);
    expect(await screen.findByText("a.txt")).toBeTruthy();
    expect(screen.getByText("2.0 KB")).toBeTruthy();
    expect(
      screen.getByText(
        t("outputs.preview.zipTotal", { total: 2, size: "2.0 KB" }),
      ),
    ).toBeTruthy();
    expect(f).toHaveBeenCalledWith("/z?view=1&zip=1", {
      credentials: "same-origin",
    });
    expect(zipUrl("/z")).toBe("/z?zip=1");
  });

  it("a_cut_list_says_how_many_there_are_and_a_bad_zip_fails", async () => {
    vi.stubGlobal(
      "fetch",
      vi.fn(async () => ({
        ok: true,
        json: async () => ({
          entries: [{ name: "a", size: 1, dir: false }],
          total: 5000,
          size: 9,
        }),
      })),
    );
    render(<ZipView url="/z" />);
    await waitFor(() =>
      expect(
        screen.getByText(
          t("outputs.preview.zipCount", { total: 5000, shown: 1 }),
        ),
      ).toBeTruthy(),
    );
    cleanup();
    vi.stubGlobal(
      "fetch",
      vi.fn(async () => ({ ok: false })),
    );
    render(<ZipView url="/z" />);
    expect(await screen.findByText(t("outputs.preview.failed"))).toBeTruthy();
  });
});
