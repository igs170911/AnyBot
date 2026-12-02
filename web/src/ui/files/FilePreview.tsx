import { Download, X } from "lucide-react";
import { useEffect, useState } from "react";
import { useT } from "../../i18n";
import { humanBytes } from "../../lib/activityState";
import { Button } from "../Button";
import { CodeBlock } from "../markdown/CodeBlock";
import { Markdown } from "../markdown/Markdown";
import { parseCsv } from "./csv";
import { KindIcon } from "./fileBits";
import "./files.css";

/** What the preview needs to know about a file, wherever it lives. */
export type Previewable = {
  name: string;
  mime: string;
  kind: string;
  bytes: number;
  /** Start of its SHA-256, for checking a download. */
  sha12?: string;
  /** Address of the bytes; opening it counts as seen. */
  viewUrl: string;
  downloadUrl: string;
};

/** Most of a text file shown. */
const TEXT_LIMIT = 200_000;

export type PreviewKind =
  | "image"
  | "pdf"
  | "audio"
  | "video"
  | "html"
  | "markdown"
  | "table"
  | "text"
  | "none";

/** How a file is shown, by its media type. */
export function previewKind(mime: string): PreviewKind {
  if (/^image\/(png|jpeg|gif|webp)$/.test(mime)) return "image";
  if (mime === "application/pdf") return "pdf";
  if (mime.startsWith("audio/")) return "audio";
  if (mime.startsWith("video/")) return "video";
  if (mime === "text/html") return "html";
  if (mime === "text/markdown") return "markdown";
  if (mime === "text/csv" || mime === "text/tab-separated-values")
    return "table";
  if (
    mime.startsWith("text/") ||
    mime === "application/json" ||
    mime === "image/svg+xml"
  )
    return "text";
  return "none";
}

function extOf(name: string): string | undefined {
  const i = name.lastIndexOf(".");
  return i < 0 ? undefined : name.slice(i + 1).toLowerCase();
}

function useText(url: string, wanted: boolean): string | null | undefined {
  // undefined: loading; null: could not be read
  const [text, setText] = useState<string | null | undefined>(undefined);
  useEffect(() => {
    if (!wanted) return;
    let live = true;
    setText(undefined);
    fetch(url, { credentials: "same-origin" })
      .then((r) => (r.ok ? r.text() : null))
      .then((s) => live && setText(s === null ? null : s.slice(0, TEXT_LIMIT)))
      .catch(() => live && setText(null));
    return () => {
      live = false;
    };
  }, [url, wanted]);
  return text;
}

/** Cells and rows carry their position as an id: the table never reorders. */
function withIds<T>(items: T[]): { id: number; v: T }[] {
  return items.map((v, id) => ({ id, v }));
}

function Table({ rows }: { rows: string[][] }) {
  const [head, ...body] = withIds(rows);
  return (
    <div className="fp-table">
      <table>
        <thead>
          <tr>
            {withIds(head?.v ?? []).map((c) => (
              <th key={c.id}>{c.v}</th>
            ))}
          </tr>
        </thead>
        <tbody>
          {body.map((r) => (
            <tr key={r.id}>
              {withIds(r.v).map((c) => (
                <td key={c.id}>{c.v}</td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

function Body({ f }: { f: Previewable }) {
  const t = useT();
  const kind = previewKind(f.mime);
  const text = useText(
    f.viewUrl,
    kind === "markdown" || kind === "table" || kind === "text",
  );
  switch (kind) {
    case "image":
      return <img className="fp-image" src={f.viewUrl} alt={f.name} />;
    case "pdf":
      return <iframe className="fp-frame" src={f.viewUrl} title={f.name} />;
    case "audio":
      return (
        <audio className="fp-audio" src={f.viewUrl} controls>
          <track kind="captions" />
        </audio>
      );
    case "video":
      return (
        <video className="fp-video" src={f.viewUrl} controls>
          <track kind="captions" />
        </video>
      );
    case "html":
      // no scripts, no same-origin: it cannot read the login or call out
      return (
        <iframe
          className="fp-frame"
          src={f.viewUrl}
          title={f.name}
          sandbox=""
        />
      );
    case "none":
      return <p className="fp-none">{t("outputs.preview.none")}</p>;
    default:
  }
  if (text === undefined)
    return <p className="fp-none">{t("outputs.preview.loading")}</p>;
  if (text === null)
    return <p className="fp-none">{t("outputs.preview.failed")}</p>;
  if (kind === "markdown")
    return (
      <div className="fp-md">
        <Markdown text={text} />
      </div>
    );
  if (kind === "table")
    return <Table rows={parseCsv(text, f.mime === "text/csv" ? "," : "\t")} />;
  return <CodeBlock code={text} lang={extOf(f.name)} />;
}

/** The preview dialog: shows the file where the browser can, and always offers 「下載」. */
export function FilePreview({
  file,
  onClose,
}: {
  file: Previewable;
  onClose: () => void;
}) {
  const t = useT();
  useEffect(() => {
    const key = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, [onClose]);
  return (
    <div className="overlay">
      <div
        className="dialog wide file-preview"
        role="dialog"
        aria-modal="true"
        aria-label={file.name}
      >
        <header className="fp-head">
          <KindIcon kind={file.kind} />
          <div className="fp-title">
            <b>{file.name}</b>
            <span className="sub">
              {humanBytes(file.bytes)}
              {file.sha12 ? ` · SHA-256 ${file.sha12}` : ""}
            </span>
          </div>
          <a className="btn sm" href={file.downloadUrl} download={file.name}>
            <Download size={14} />
            {t("outputs.download")}
          </a>
          <Button
            variant="ghost"
            size="sm"
            aria-label={t("common.close")}
            onClick={onClose}
          >
            <X size={16} />
          </Button>
        </header>
        <div className="fp-body">
          <Body f={file} />
        </div>
      </div>
    </div>
  );
}
