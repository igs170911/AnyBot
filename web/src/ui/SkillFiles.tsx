import { useEffect, useRef, useState } from "react";
import { useT } from "../i18n";
import type { FileChange } from "../lib/api";
import { DiffLines } from "./DiffLines";
import { Tag } from "./Tag";
import "./skillConfirm.css";

/** The text of one file, read once when it is shown. `read` fetches it. */
export function FileText({
  read,
}: {
  read: () => Promise<{ text: string | null }>;
}) {
  const tr = useT();
  const [text, setText] = useState<string | null | undefined>(undefined);
  const reading = useRef(read);
  useEffect(() => {
    reading
      .current()
      .then((f) => setText(f.text))
      .catch(() => setText(null));
  }, []);
  if (text === undefined) return null;
  return <pre className="sk-file">{text ?? tr("skills.detail.binary")}</pre>;
}

/** A size as `3 KB` (never less than 1). */
export function kb(size: number): string {
  return `${Math.max(1, Math.round(size / 1024))} KB`;
}

/** Files that differ between two versions: what happened to each, and its lines. */
export function ChangeList({ changes }: { changes: FileChange[] }) {
  const tr = useT();
  if (changes.length === 0)
    return <span className="sk-caption">{tr("skills.detail.noDiff")}</span>;
  return (
    <div className="sk-stack">
      {changes.map((c) => (
        <div key={c.path} className="sk-change">
          <span>
            <Tag>{tr(`skills.diff.${c.kind}`)}</Tag> <code>{c.path}</code>
          </span>
          {c.lines.length > 0 ? (
            <DiffLines lines={c.lines} />
          ) : (
            <span className="sk-caption">{tr("skills.diff.nothing")}</span>
          )}
        </div>
      ))}
    </div>
  );
}
