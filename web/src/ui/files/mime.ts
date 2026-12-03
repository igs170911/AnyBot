/** The media type and kind of a file known only by its name (a work folder listing). */
import type { FileKind } from "../../lib/activityApi";

const BY_EXT: Record<string, [string, FileKind]> = {
  png: ["image/png", "image"],
  jpg: ["image/jpeg", "image"],
  jpeg: ["image/jpeg", "image"],
  gif: ["image/gif", "image"],
  webp: ["image/webp", "image"],
  avif: ["image/avif", "image"],
  bmp: ["image/bmp", "image"],
  ico: ["image/x-icon", "image"],
  svg: ["image/svg+xml", "image"],
  pdf: ["application/pdf", "doc"],
  md: ["text/markdown", "doc"],
  markdown: ["text/markdown", "doc"],
  txt: ["text/plain", "doc"],
  log: ["text/plain", "doc"],
  csv: ["text/csv", "sheet"],
  tsv: ["text/tab-separated-values", "sheet"],
  xlsx: [
    "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
    "sheet",
  ],
  xls: ["application/vnd.ms-excel", "sheet"],
  ods: ["application/vnd.oasis.opendocument.spreadsheet", "sheet"],
  docx: [
    "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
    "doc",
  ],
  pptx: [
    "application/vnd.openxmlformats-officedocument.presentationml.presentation",
    "doc",
  ],
  ppt: ["application/vnd.ms-powerpoint", "doc"],
  odp: ["application/vnd.oasis.opendocument.presentation", "doc"],
  odt: ["application/vnd.oasis.opendocument.text", "doc"],
  doc: ["application/msword", "doc"],
  rtf: ["application/rtf", "doc"],
  html: ["text/html", "code"],
  htm: ["text/html", "code"],
  json: ["application/json", "code"],
  ipynb: ["application/x-ipynb+json", "code"],
  zip: ["application/zip", "other"],
  mp3: ["audio/mpeg", "media"],
  wav: ["audio/wav", "media"],
  ogg: ["audio/ogg", "media"],
  m4a: ["audio/mp4", "media"],
  flac: ["audio/flac", "media"],
  aac: ["audio/aac", "media"],
  opus: ["audio/ogg", "media"],
  mov: ["video/quicktime", "media"],
  diff: ["text/x-diff", "code"],
  patch: ["text/x-diff", "code"],
  mmd: ["text/vnd.mermaid", "code"],
  mp4: ["video/mp4", "media"],
  webm: ["video/webm", "media"],
};
const CODE = [
  "rs",
  "ts",
  "tsx",
  "js",
  "jsx",
  "py",
  "go",
  "java",
  "c",
  "h",
  "cpp",
  "rb",
  "php",
  "sh",
  "sql",
  "yaml",
  "yml",
  "toml",
  "xml",
  "css",
  "scss",
  "lua",
  "kt",
  "swift",
  "ini",
  "conf",
  "lock",
  "vue",
];

export function guessType(name: string): { mime: string; kind: FileKind } {
  const ext = name.includes(".")
    ? (name.split(".").pop() ?? "").toLowerCase()
    : "";
  const hit = BY_EXT[ext];
  if (hit) return { mime: hit[0], kind: hit[1] };
  if (CODE.includes(ext)) return { mime: "text/plain", kind: "code" };
  return { mime: "application/octet-stream", kind: "other" };
}
