import { useT } from "../../i18n";
import { type FileInfo, fileUrl } from "../../lib/activityApi";
import { humanBytes, whenText } from "../../lib/activityState";
import type { Bot } from "../../lib/api";
import { KindIcon } from "../../ui/files/fileBits";
import { TickButton } from "../../ui/files/ViewsPopover";
import { RowButton } from "../../ui/RowButton";
import type { FileLayout } from "./FileFilters";

/** One file of the page: a thumbnail or icon, its name and size, who it came from. */
export function FileItem({
  file,
  bot,
  layout,
  now,
  onOpen,
}: {
  file: FileInfo;
  bot: Bot | undefined;
  layout: FileLayout;
  now: number;
  onOpen: () => void;
}) {
  const t = useT();
  return (
    <li className="fi" data-layout={layout} data-kind={file.kind}>
      <RowButton className="fi-open" onClick={onOpen} aria-label={file.name}>
        <span className="fi-thumb">
          {file.kind === "image" && file.mime !== "image/svg+xml" ? (
            <img src={fileUrl(file.id, "thumb")} alt="" loading="lazy" />
          ) : (
            <KindIcon kind={file.kind} size={layout === "grid" ? 36 : 20} />
          )}
        </span>
        <span className="fi-info">
          <b className="fi-name">{file.name}</b>
          <span className="sub">
            {humanBytes(file.bytes)} · {bot?.name ?? ""}
            {file.dir === "in" ? ` · ${t("outputs.fromYou")}` : ""} ·{" "}
            {whenText(file.created_ms, now)}
          </span>
        </span>
      </RowButton>
      {file.dir === "out" ? (
        <TickButton id={file.id} viewed={file.viewed} />
      ) : null}
    </li>
  );
}
