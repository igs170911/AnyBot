import { File as FileIcon, Paperclip, X } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { t, useT } from "../../i18n";
import type { AttachmentInfo } from "../../lib/api";
import { RowButton } from "../../ui/RowButton";
import { humanSize } from "./attachmentState";

/** The paperclip: opens the system's file picker. */
export function PaperclipButton({ onPick }: { onPick: (f: File[]) => void }) {
  useT();
  const input = useRef<HTMLInputElement>(null);
  return (
    <span className="composer-attach">
      <RowButton
        className="round ghost"
        aria-label={t("chat.files.attach")}
        onClick={() => input.current?.click()}
      >
        <Paperclip size={18} />
      </RowButton>
      <input
        ref={input}
        type="file"
        multiple
        hidden
        data-testid="file-input"
        onChange={(e) => {
          onPick(Array.from(e.target.files ?? []));
          e.target.value = "";
        }}
      />
    </span>
  );
}

/** Files dragged onto the window: a cover says so, a drop adds them. */
export function useDropFiles(onDrop: (f: File[]) => void) {
  const [over, setOver] = useState(false);
  useEffect(() => {
    let depth = 0;
    const hasFiles = (e: DragEvent) =>
      Array.from(e.dataTransfer?.types ?? []).includes("Files");
    const enter = (e: DragEvent) => {
      if (!hasFiles(e)) return;
      e.preventDefault();
      depth += 1;
      setOver(true);
    };
    const hover = (e: DragEvent) => hasFiles(e) && e.preventDefault();
    const leave = (e: DragEvent) => {
      if (!hasFiles(e)) return;
      depth = Math.max(0, depth - 1);
      if (depth === 0) setOver(false);
    };
    const drop = (e: DragEvent) => {
      if (!hasFiles(e)) return;
      e.preventDefault();
      depth = 0;
      setOver(false);
      onDrop(Array.from(e.dataTransfer?.files ?? []));
    };
    window.addEventListener("dragenter", enter);
    window.addEventListener("dragover", hover);
    window.addEventListener("dragleave", leave);
    window.addEventListener("drop", drop);
    return () => {
      window.removeEventListener("dragenter", enter);
      window.removeEventListener("dragover", hover);
      window.removeEventListener("dragleave", leave);
      window.removeEventListener("drop", drop);
    };
  }, [onDrop]);
  return over;
}

export function DropCover() {
  useT();
  return (
    <div className="drop-cover" aria-live="polite">
      <Paperclip size={22} />
      {t("chat.files.dropHere")}
    </div>
  );
}

/** One file as a small card: a picture shows itself, the rest an icon. */
export function FileCard(props: {
  file: AttachmentInfo;
  onRemove?: () => void;
}) {
  useT();
  const { file, onRemove } = props;
  const href = `/api/attachments/${file.id}`;
  return (
    <span className="file-card">
      {file.image ? (
        <a href={href} target="_blank" rel="noreferrer">
          <img src={href} alt={file.name} className="file-thumb" />
        </a>
      ) : (
        <FileIcon size={16} className="file-icon" />
      )}
      <span className="file-name">
        {file.image ? null : (
          <a href={href} download={file.name}>
            {file.name}
          </a>
        )}
        {file.image ? file.name : null}
      </span>
      <span className="file-size">{humanSize(file.bytes)}</span>
      {onRemove ? (
        <RowButton
          className="file-x"
          aria-label={t("chat.files.remove", { name: file.name })}
          onClick={onRemove}
        >
          <X size={14} />
        </RowButton>
      ) : null}
    </span>
  );
}

/** The files chosen for the next message, and the red line if one was refused. */
export function Chips(props: {
  files: AttachmentInfo[];
  busy: boolean;
  error: string;
  onRemove: (id: string) => void;
}) {
  useT();
  if (props.files.length === 0 && !props.busy && !props.error) return null;
  return (
    <div className="chips">
      {props.error ? (
        <p className="error" role="alert">
          {props.error}
        </p>
      ) : null}
      <div className="chip-row">
        {props.files.map((f) => (
          <FileCard key={f.id} file={f} onRemove={() => props.onRemove(f.id)} />
        ))}
        {props.busy ? (
          <span className="sub">{t("chat.files.uploading")}</span>
        ) : null}
      </div>
    </div>
  );
}
