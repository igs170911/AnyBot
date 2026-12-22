import { Download, X } from "lucide-react";
import { useEffect, useState } from "react";
import { useT } from "../../i18n";
import { humanBytes } from "../../lib/activityState";
import { isEscape } from "../../lib/ime";
import { Button } from "../Button";
import { CodeBlock } from "../markdown/CodeBlock";
import { Diagram } from "../markdown/diagram/Diagram";
import { Markdown } from "../markdown/Markdown";
import { parseCsv } from "./csv";
import { DocxView } from "./DocxView";
import { KindIcon } from "./fileBits";
import { MediaView } from "./MediaView";
import { NotebookView } from "./NotebookView";
import { OfficeView } from "./OfficeView";
import { PdfView } from "./PdfView";
import { langOf, previewKind } from "./previewKind";
import { SvgView } from "./SvgView";
import { Table } from "./Table";
import { Workbook } from "./Workbook";
import { ZipView } from "./ZipView";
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

function Body({ f }: { f: Previewable }) {
  const t = useT();
  const kind = previewKind(f.mime);
  const text = useText(
    f.viewUrl,
    kind === "markdown" ||
      kind === "table" ||
      kind === "text" ||
      kind === "mermaid",
  );
  switch (kind) {
    case "image":
      return <img className="fp-image" src={f.viewUrl} alt={f.name} />;
    case "svg":
      return <SvgView f={f} />;
    case "pdf":
      return <PdfView url={f.viewUrl} />;
    case "zip":
      return <ZipView url={f.viewUrl} />;
    case "notebook":
      return <NotebookView url={f.viewUrl} />;
    case "audio":
    case "video":
      return <MediaView f={f} video={kind === "video"} />;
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
    case "docx":
      return <DocxView url={f.viewUrl} />;
    case "office":
      return <OfficeView url={f.viewUrl} />;
    case "workbook":
      return <Workbook url={f.viewUrl} />;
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
  if (kind === "mermaid")
    return <Diagram kind="mermaid" code={text} lang="mermaid" />;
  if (kind === "table")
    return <Table rows={parseCsv(text, f.mime === "text/csv" ? "," : "\t")} />;
  return <CodeBlock code={text} lang={langOf(f.name)} />;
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
    const key = (e: KeyboardEvent) => isEscape(e) && onClose();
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
