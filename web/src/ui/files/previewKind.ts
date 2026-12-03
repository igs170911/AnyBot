/** How a file is shown in the preview, decided by its media type. */

export type PreviewKind =
  | "image"
  | "svg"
  | "pdf"
  | "audio"
  | "video"
  | "html"
  | "markdown"
  | "mermaid"
  | "table"
  | "workbook"
  | "docx"
  | "office"
  | "zip"
  | "notebook"
  | "text"
  | "none";

/** Excel and OpenDocument sheets: read by the server, shown as tables. */
export function isWorkbook(mime: string): boolean {
  return (
    mime.startsWith(
      "application/vnd.openxmlformats-officedocument.spreadsheetml",
    ) ||
    mime === "application/vnd.ms-excel" ||
    mime === "application/vnd.oasis.opendocument.spreadsheet"
  );
}

/** A Word file: drawn in the browser by docx-preview. */
export function isDocx(mime: string): boolean {
  return (
    mime ===
    "application/vnd.openxmlformats-officedocument.wordprocessingml.document"
  );
}

const OFFICE = new Set([
  "application/vnd.openxmlformats-officedocument.presentationml.presentation",
  "application/vnd.ms-powerpoint",
  "application/vnd.oasis.opendocument.presentation",
  "application/vnd.oasis.opendocument.text",
  "application/msword",
  "application/rtf",
]);

/** PowerPoint, OpenDocument text and presentations, and the old Word formats: the server converts them. */
export function isOffice(mime: string): boolean {
  return OFFICE.has(mime);
}

/** How a file is shown, by its media type. */
export function previewKind(mime: string): PreviewKind {
  if (
    /^image\/(png|jpeg|gif|webp|avif|bmp|x-icon|vnd\.microsoft\.icon)$/.test(
      mime,
    )
  )
    return "image";
  if (mime === "image/svg+xml") return "svg";
  if (mime === "application/pdf") return "pdf";
  if (mime.startsWith("audio/")) return "audio";
  if (mime.startsWith("video/")) return "video";
  if (mime === "text/html") return "html";
  if (mime === "text/markdown") return "markdown";
  if (mime === "text/vnd.mermaid") return "mermaid";
  if (isWorkbook(mime)) return "workbook";
  if (isDocx(mime)) return "docx";
  if (isOffice(mime)) return "office";
  if (mime === "application/zip") return "zip";
  if (mime === "application/x-ipynb+json") return "notebook";
  if (mime === "text/csv" || mime === "text/tab-separated-values")
    return "table";
  if (mime.startsWith("text/") || mime === "application/json") return "text";
  return "none";
}

const LANG: Record<string, string> = { patch: "diff" };

/** The file's extension in lower case. */
export function extOf(name: string): string | undefined {
  const i = name.lastIndexOf(".");
  return i < 0 ? undefined : name.slice(i + 1).toLowerCase();
}

/** The language its source is coloured as. */
export function langOf(name: string): string | undefined {
  const e = extOf(name);
  return e === undefined ? undefined : (LANG[e] ?? e);
}
