import { useT } from "../../../i18n";
import type { FileChange } from "../../../lib/api";
import { DiffLines } from "../../../ui/DiffLines";
import { Tag } from "../../../ui/Tag";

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
