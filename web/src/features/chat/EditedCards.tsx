import { useState } from "react";
import { useT } from "../../i18n";
import { workdirUrl } from "../../lib/activityApi";
import { KindIcon } from "../../ui/files/fileBits";
import { FilePreview } from "../../ui/files/LazyFilePreview";
import { guessType } from "../../ui/files/mime";
import "../../ui/files/files.css";
import "./fileCards.css";
import { Button } from "../../ui/Button";
import { RowButton } from "../../ui/RowButton";
import { EDITED_LIMIT, type Edited } from "./editedFiles";

function EditedCard({
  bot,
  thread,
  f,
}: {
  bot: number;
  thread?: number;
  f: Edited;
}) {
  const t = useT();
  const name = f.path.split("/").pop() ?? f.path;
  const dir = f.path.includes("/")
    ? f.path.slice(0, f.path.lastIndexOf("/"))
    : "";
  const { mime, kind } = guessType(name);
  // undefined: not opened; number: opened, size in bytes; null: the file is gone
  const [size, setSize] = useState<number | null | undefined>(undefined);
  const [gone, setGone] = useState(false);
  const open = () =>
    fetch(workdirUrl(bot, f.path, false, thread), {
      method: "HEAD",
      credentials: "same-origin",
    })
      .then((r) => {
        setGone(!r.ok);
        setSize(r.ok ? Number(r.headers.get("content-length") ?? 0) : null);
      })
      .catch(() => setSize(0));
  return (
    <div
      className="fc"
      data-kind={kind}
      data-edited={f.created ? "new" : "changed"}
    >
      <RowButton
        className="fc-open"
        aria-label={name}
        onClick={() => void open()}
      >
        {kind === "image" && mime !== "image/svg+xml" ? (
          <img
            className="fc-thumb"
            src={workdirUrl(bot, f.path, false, thread)}
            alt=""
            loading="lazy"
          />
        ) : (
          <span className="fc-icon">
            <KindIcon kind={kind} size={22} />
          </span>
        )}
        <span className="fc-info">
          <b>{name}</b>
          <span className="sub">
            {gone
              ? t("outputs.edited.gone")
              : `${t(f.created ? "outputs.edited.created" : "outputs.edited.changed")}${dir ? ` · ${dir}` : ""}`}
          </span>
        </span>
      </RowButton>
      <a
        className="btn sm fc-dl"
        href={workdirUrl(bot, f.path, true, thread)}
        download={name}
        aria-label={`${t("outputs.download")} ${name}`}
      >
        {t("outputs.download")}
      </a>
      {typeof size === "number" ? (
        <FilePreview
          file={{
            name,
            mime,
            kind,
            bytes: size,
            viewUrl: workdirUrl(bot, f.path, false, thread),
            downloadUrl: workdirUrl(bot, f.path, true, thread),
          }}
          onClose={() => setSize(undefined)}
        />
      ) : null}
    </div>
  );
}

/** Cards for the files the Bot wrote or changed in a turn (no ✓: that belongs to sent files). */
export function EditedCards({
  bot,
  thread,
  files,
}: {
  bot: number;
  thread?: number;
  files: Edited[];
}) {
  const t = useT();
  const [all, setAll] = useState(false);
  const shown = all ? files : files.slice(0, EDITED_LIMIT);
  const rest = files.length - shown.length;
  return (
    <>
      {shown.map((f) => (
        <EditedCard key={f.path} bot={bot} thread={thread} f={f} />
      ))}
      {rest > 0 || (all && files.length > EDITED_LIMIT) ? (
        <Button variant="ghost" size="sm" onClick={() => setAll(!all)}>
          {rest > 0
            ? t("outputs.edited.more", { n: rest })
            : t("outputs.edited.less")}
        </Button>
      ) : null}
    </>
  );
}
