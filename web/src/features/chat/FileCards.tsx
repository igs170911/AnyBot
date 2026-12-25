import { useEffect, useState } from "react";
import { useT } from "../../i18n";
import { activityApi, fileUrl } from "../../lib/activityApi";
import { humanBytes } from "../../lib/activityState";
import type { StepLine } from "../../lib/chatTypes";
import { onServerEvent } from "../../lib/eventStream";
import { KindIcon } from "../../ui/files/fileBits";
import { FilePreview } from "../../ui/files/LazyFilePreview";
import { TickButton } from "../../ui/files/ViewsPopover";
import "../../ui/files/files.css";
import "./fileCards.css";
import { RowButton } from "../../ui/RowButton";
import { EditedCards } from "./EditedCards";
import { editedFiles } from "./editedFiles";

type Sent = {
  id: string;
  name: string;
  bytes: number;
  mime: string;
  kind: string;
  sha256: string;
};

/** The files a turn handed over with send_file, or a screenshot it put in the chat (`show`). */
export function sentFiles(steps: StepLine[] | undefined): Sent[] {
  const out: Sent[] = [];
  for (const s of steps ?? []) {
    if (
      s.state === "done" &&
      s.detail?.kind === "file" &&
      (s.name === "send_file" || s.detail.shown === true)
    ) {
      out.push(s.detail.file);
    }
  }
  return out;
}

/** Whether a device has opened the file; follows `file.viewed` events. */
function useViewed(id: string): boolean {
  const [viewed, setViewed] = useState(false);
  useEffect(() => {
    let live = true;
    const ask = () =>
      activityApi
        .file(id)
        .then((r) => live && setViewed(r.file.viewed))
        .catch(() => undefined);
    void ask();
    const off = onServerEvent((e) => {
      const b = e.body as { file_id?: string } | null;
      if (e.kind === "file.viewed" && b?.file_id === id) void ask();
    });
    return () => {
      live = false;
      off();
    };
  }, [id]);
  return viewed;
}

function Card({ f }: { f: Sent }) {
  const t = useT();
  const viewed = useViewed(f.id);
  const [open, setOpen] = useState(false);
  return (
    <div className="fc" data-kind={f.kind}>
      <RowButton
        className="fc-open"
        aria-label={f.name}
        onClick={() => setOpen(true)}
      >
        {f.kind === "image" && f.mime !== "image/svg+xml" ? (
          <img
            className="fc-thumb"
            src={fileUrl(f.id, "thumb")}
            alt=""
            loading="lazy"
          />
        ) : (
          <span className="fc-icon">
            <KindIcon kind={f.kind} size={22} />
          </span>
        )}
        <span className="fc-info">
          <b>{f.name}</b>
          <span className="sub">
            {t(`outputs.kind.${f.kind}` as "outputs.kind.doc")} ·{" "}
            {humanBytes(f.bytes)}
          </span>
        </span>
      </RowButton>
      <a
        className="btn sm fc-dl"
        href={fileUrl(f.id, "download")}
        download={f.name}
        aria-label={`${t("outputs.download")} ${f.name}`}
      >
        {t("outputs.download")}
      </a>
      <TickButton id={f.id} viewed={viewed} />
      {open ? (
        <FilePreview
          file={{
            name: f.name,
            mime: f.mime,
            kind: f.kind,
            bytes: f.bytes,
            sha12: f.sha256.slice(0, 12),
            viewUrl: fileUrl(f.id, "view"),
            downloadUrl: fileUrl(f.id, "download"),
          }}
          onClose={() => setOpen(false)}
        />
      ) : null}
    </div>
  );
}

/** Cards for the files a reply handed over (name, size, thumbnail, ✓ / ✓✓) and the ones the Bot wrote or changed. */
export function FileCards({
  steps,
  botId,
  threadId,
}: {
  steps: StepLine[] | undefined;
  /** The Bot whose work folder the edits went to; without it only sent files show. */
  botId?: number;
  /** The conversation: one in a project has its edits there. */
  threadId?: number;
}) {
  const files = sentFiles(steps);
  const edited = botId === undefined ? [] : editedFiles(steps);
  if (files.length === 0 && edited.length === 0) return null;
  return (
    <div className="fcs">
      {files.map((f) => (
        <Card key={f.id} f={f} />
      ))}
      {botId !== undefined && edited.length > 0 ? (
        <EditedCards bot={botId} thread={threadId} files={edited} />
      ) : null}
    </div>
  );
}
