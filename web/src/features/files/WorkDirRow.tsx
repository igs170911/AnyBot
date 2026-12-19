import { Download, Folder, Pencil, Trash2 } from "lucide-react";
import { useT } from "../../i18n";
import { type DirEntry, workdirUrl } from "../../lib/activityApi";
import { humanBytes, whenText } from "../../lib/activityState";
import { Checkbox } from "../../ui/Checkbox";
import { KindIcon } from "../../ui/files/fileBits";
import { guessType } from "../../ui/files/mime";
import { type RowAction, RowActions } from "../../ui/RowActions";
import { RowButton } from "../../ui/RowButton";

function triggerDownload(url: string, name: string) {
  const a = document.createElement("a");
  a.href = url;
  a.download = name;
  document.body.appendChild(a);
  a.click();
  a.remove();
}

/** One file or folder row inside the Bot's work folder list. */
export function WorkDirRow({
  bot,
  entry,
  fullPath,
  now,
  checked,
  onToggle,
  onOpen,
  onRename,
  onDelete,
}: {
  bot: number;
  entry: DirEntry;
  fullPath: string;
  now: number;
  checked: boolean;
  onToggle: (on: boolean) => void;
  onOpen: () => void;
  onRename: () => void;
  onDelete: () => void;
}) {
  const t = useT();
  const primary = entry.dir
    ? {
        icon: Pencil,
        label: t("outputs.work.renameItem", { name: entry.name }),
        onClick: onRename,
      }
    : {
        icon: Download,
        label: `${t("outputs.download")} ${entry.name}`,
        onClick: () =>
          triggerDownload(workdirUrl(bot, fullPath, true), entry.name),
      };
  const items: RowAction[] = entry.dir
    ? [
        {
          icon: Trash2,
          label: t("outputs.work.deleteSelected"),
          danger: true,
          onSelect: onDelete,
        },
      ]
    : [
        {
          icon: Pencil,
          label: t("outputs.work.rename"),
          onSelect: onRename,
        },
        {
          icon: Trash2,
          label: t("outputs.work.deleteSelected"),
          danger: true,
          onSelect: onDelete,
        },
      ];

  return (
    <li>
      <Checkbox
        label={t("outputs.work.pick", { name: entry.name })}
        checked={checked}
        onChange={onToggle}
      />
      <RowButton className="wd-row" onClick={onOpen}>
        {entry.dir ? (
          <Folder size={18} aria-hidden="true" />
        ) : (
          <KindIcon kind={guessType(entry.name).kind} size={18} />
        )}
        <b>{entry.name}</b>
        <span className="sub">
          {entry.dir ? "" : humanBytes(entry.bytes)}{" "}
          {whenText(entry.mtime_ms, now)}
        </span>
      </RowButton>
      <RowActions primary={primary} items={items} />
    </li>
  );
}
