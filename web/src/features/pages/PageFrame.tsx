import {
  BookmarkPlus,
  Check,
  Code2,
  Copy,
  Download,
  Eye,
  RotateCcw,
} from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import { useT } from "../../i18n";
import type { PageDetail } from "../../lib/api/pages";
import { copyText } from "../../lib/clipboard";
import { memoryApi } from "../../lib/memoryApi";
import { Button } from "../../ui/Button";
import { IconButton } from "../../ui/IconButton";
import { useThemeName } from "../../ui/markdown/diagram/tokens";
import {
  buildSrcdoc,
  MESSAGE_TYPE,
  readVars,
  THEME_TYPE,
} from "../../ui/markdown/widget/srcdoc";
import { Select } from "../../ui/Select";
import { saving } from "../../ui/toastStore";
import "./pages.css";

const MAX_SEND_TEXT = 2000;
const SEND_GAP_MS = 1500;

function extractPageText(page: PageDetail): string {
  const parts: string[] = [];
  if (page.summary.trim()) parts.push(page.summary.trim());
  const doc = new DOMParser().parseFromString(page.code, "text/html");
  for (const el of doc.querySelectorAll("script,style")) el.remove();
  const text = (doc.body.textContent ?? "")
    .split("\n")
    .map((l) => l.trim())
    .filter(Boolean)
    .join("\n");
  if (text) parts.push(text);
  parts.push(`Page: #/pages/${page.id} (v${page.version})`);
  return parts.join("\n\n");
}

function downloadHtml(title: string, html: string) {
  const safe = (title || "page").replace(/[^\w\u4e00-\u9fff-]+/g, "_");
  const blob = new Blob([html], { type: "text/html;charset=utf-8" });
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = `${safe}.html`;
  a.click();
  URL.revokeObjectURL(url);
}

/** Interactive sandboxed canvas frame for a Page, with source view, export and version restore. */
export function PageFrame({
  page,
  onSend,
  onRestore,
  extraTools,
}: {
  page: PageDetail;
  /** Optional handler when an interactive element calls `anybot.send(...)`. */
  onSend?: (text: string) => void;
  /** Called when the person restores an earlier version. */
  onRestore?: (version: number) => void;
  extraTools?: React.ReactNode;
}) {
  const t = useT();
  const frame = useRef<HTMLIFrameElement>(null);
  const sendRef = useRef(onSend);
  sendRef.current = onSend;
  const [showSource, setShowSource] = useState(false);
  const [copied, setCopied] = useState(false);
  const [savedNote, setSavedNote] = useState(false);
  const [pickedVersion, setPickedVersion] = useState(String(page.version));
  const theme = useThemeName();

  useEffect(() => {
    setPickedVersion(String(page.version));
  }, [page.version]);

  const srcdoc = useMemo(() => buildSrcdoc(page.code, readVars()), [page.code]);

  useEffect(() => {
    let last = Number.NEGATIVE_INFINITY;
    const onMessage = (e: MessageEvent) => {
      if (!frame.current || e.source !== frame.current.contentWindow) return;
      const d = e.data as {
        type?: unknown;
        kind?: unknown;
        text?: unknown;
      } | null;
      if (!d || d.type !== MESSAGE_TYPE || d.kind !== "send") return;
      if (typeof d.text !== "string") return;
      const s = d.text.trim();
      if (!s || s.length > MAX_SEND_TEXT) return;
      if (document.activeElement !== frame.current) return;
      if (e.timeStamp - last < SEND_GAP_MS) return;
      last = e.timeStamp;
      sendRef.current?.(s);
    };
    window.addEventListener("message", onMessage);
    return () => window.removeEventListener("message", onMessage);
  }, []);

  useEffect(() => {
    if (theme === undefined) return;
    frame.current?.contentWindow?.postMessage(
      { type: THEME_TYPE, vars: readVars() },
      "*",
    );
  }, [theme]);

  const versions = page.versions ?? [];
  const chosenNum = Number(pickedVersion);
  const canRestore =
    onRestore !== undefined &&
    Number.isInteger(chosenNum) &&
    chosenNum > 0 &&
    chosenNum !== page.version;

  return (
    <div className="page-frame-wrap">
      <div className="page-bar">
        <div className="page-bar-group">
          {versions.length > 1 ? (
            <>
              <Select
                label={t("pages.versionsLabel")}
                value={pickedVersion}
                options={versions.map((v) => ({
                  value: String(v.version),
                  label: t("pages.version", { v: v.version }),
                }))}
                onChange={setPickedVersion}
              />
              {canRestore ? (
                <Button size="sm" onClick={() => onRestore(chosenNum)}>
                  <RotateCcw size={14} />
                  {t("pages.restore")}
                </Button>
              ) : null}
            </>
          ) : null}
        </div>
        <div className="page-bar-group">
          <IconButton
            icon={showSource ? Eye : Code2}
            label={t(showSource ? "pages.viewPreview" : "pages.viewSource")}
            onClick={() => setShowSource((v) => !v)}
          />
          <IconButton
            icon={copied ? Check : Copy}
            label={t(copied ? "pages.copied" : "pages.copyCode")}
            onClick={() => {
              void copyText(page.code).then(() => {
                setCopied(true);
                window.setTimeout(() => setCopied(false), 1500);
              });
            }}
          />
          <IconButton
            icon={savedNote ? Check : BookmarkPlus}
            label={t(savedNote ? "pages.savedNote" : "pages.saveAsNote")}
            onClick={() => {
              void saving(() =>
                memoryApi.create(
                  page.title,
                  extractPageText(page),
                  page.bot_id ?? undefined,
                ),
              ).then((ok) => {
                if (!ok) return;
                setSavedNote(true);
                window.setTimeout(() => setSavedNote(false), 1800);
              });
            }}
          />
          <IconButton
            icon={Download}
            label={t("pages.downloadHtml")}
            onClick={() => downloadHtml(page.title, srcdoc)}
          />
          {extraTools}
        </div>
      </div>
      {showSource ? (
        <pre className="page-source">{page.code}</pre>
      ) : (
        <iframe
          ref={frame}
          className="page-canvas"
          title={page.title}
          sandbox="allow-scripts"
          srcDoc={srcdoc}
        />
      )}
    </div>
  );
}
