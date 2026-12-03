import { describe, expect, it } from "vitest";
import { guessType } from "./mime";
import { isWorkbook, langOf, previewKind } from "./previewKind";

describe("previewKind", () => {
  it.each([
    ["image/png", "image"],
    ["image/avif", "image"],
    ["image/bmp", "image"],
    ["image/x-icon", "image"],
    ["image/svg+xml", "svg"],
    ["application/pdf", "pdf"],
    ["audio/mpeg", "audio"],
    ["audio/flac", "audio"],
    ["audio/aac", "audio"],
    ["video/mp4", "video"],
    ["video/quicktime", "video"],
    ["text/html", "html"],
    ["text/markdown", "markdown"],
    ["text/vnd.mermaid", "mermaid"],
    ["text/x-diff", "text"],
    ["text/tab-separated-values", "table"],
    ["application/json", "text"],
    ["text/x-python", "text"],
    [
      "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
      "docx",
    ],
    ["application/vnd.ms-powerpoint", "office"],
    ["application/vnd.oasis.opendocument.text", "office"],
    ["application/rtf", "office"],
    ["application/zip", "zip"],
    ["application/x-ipynb+json", "notebook"],
    ["application/octet-stream", "none"],
  ])("%s_is_shown_as_%s", (mime, kind) => {
    expect(previewKind(mime)).toBe(kind);
  });

  it("opendocument_sheets_are_workbooks", () => {
    expect(isWorkbook("application/vnd.oasis.opendocument.spreadsheet")).toBe(
      true,
    );
    expect(isWorkbook("application/pdf")).toBe(false);
  });

  it("every_new_extension_has_a_type_the_preview_knows", () => {
    for (const [name, kind] of [
      ["a.avif", "image"],
      ["a.bmp", "image"],
      ["a.ico", "image"],
      ["a.svg", "svg"],
      ["a.flac", "audio"],
      ["a.aac", "audio"],
      ["a.opus", "audio"],
      ["a.mov", "video"],
      ["a.diff", "text"],
      ["a.patch", "text"],
      ["a.mmd", "mermaid"],
      ["a.docx", "docx"],
      ["a.pptx", "office"],
      ["a.ppt", "office"],
      ["a.odp", "office"],
      ["a.odt", "office"],
      ["a.doc", "office"],
      ["a.rtf", "office"],
      ["a.zip", "zip"],
      ["a.ipynb", "notebook"],
      ["a.pdf", "pdf"],
    ])
      expect(previewKind(guessType(name).mime)).toBe(kind);
  });

  it("a_patch_is_coloured_as_a_diff", () => {
    expect(langOf("x.patch")).toBe("diff");
    expect(langOf("x.rs")).toBe("rs");
    expect(langOf("README")).toBeUndefined();
  });
});
