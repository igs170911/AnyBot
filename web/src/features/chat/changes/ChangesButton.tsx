import { FileDiff } from "lucide-react";
import { t, useT } from "../../../i18n";
import { RowButton } from "../../../ui/RowButton";
import { Counts } from "./Counts";
import { openChanges } from "./openStore";
import { useChanges } from "./useChanges";
import "./changes.css";

/** 「+12 −3」 in the chat header of a project's conversation: opens 「改動」. Not there while nothing changed. */
export function ChangesButton({ threadId }: { threadId: number }) {
  useT();
  const { data, error } = useChanges(threadId, "start", false);
  if (!error && !data?.files.length) return null;
  const files = data?.files ?? [];
  const added = files.reduce((n, f) => n + f.added, 0);
  const removed = files.reduce((n, f) => n + f.removed, 0);
  const label = data
    ? t("changes.open", {
        files: files.length + data.more,
        added,
        removed,
      })
    : t("changes.openPlain");
  return (
    <RowButton
      className="changes-btn"
      title={label}
      aria-label={label}
      onClick={openChanges}
    >
      <FileDiff size={16} aria-hidden="true" />
      {data ? <Counts added={added} removed={removed} /> : null}
    </RowButton>
  );
}
