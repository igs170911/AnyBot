import { useEffect, useState } from "react";
import { t, useT } from "../../../i18n";
import type { ChangedFile, Since } from "../../../lib/api/changes";
import { Button } from "../../../ui/Button";
import { Drawer } from "../../../ui/Drawer";
import { ErrorNote } from "../../../ui/ErrorNote";
import { Segmented } from "../../../ui/Segmented";
import { Skeleton } from "../../../ui/Skeleton";
import { useMedia } from "../../../ui/useMedia";
import { Counts } from "./Counts";
import { FileChange } from "./FileChange";
import { NoteShown } from "./NoteBox";
import {
  askFor,
  isOn,
  type LineNote,
  putNote,
  setNotes,
  useNotes,
} from "./notes";
import { closeChanges, useChangesOpen } from "./openStore";
import { patchLines } from "./patch";
import { RepoBar } from "./RepoBar";
import { useChanges } from "./useChanges";
import { useReview } from "./useReview";
import "./changes.css";

/** The drawer covers the chat below this width (drawer.css): sending closes it, to see the answer. */
const COVERS = "(max-width: 1100px)";
/** Files with more changed lines than this start closed. */
const LONG = 300;
/** This many files start open. */
const OPEN = 8;

/** 「改動」: everything the conversation changed in its project, with notes on lines that go back to the Bot. */
export function ChangesDrawer(props: {
  threadId: number | null;
  send: (text: string) => void;
}) {
  useT();
  const open = useChangesOpen();
  // another conversation starts with it closed
  useEffect(() => closeChanges, []);
  if (!open || props.threadId === null) return null;
  return <Changes threadId={props.threadId} send={props.send} />;
}

/** Notes whose line no longer reads as it did (or is not in this list). */
function strays<T extends LineNote>(notes: T[], files: ChangedFile[]): T[] {
  if (notes.length === 0) return notes;
  const lines = new Map(
    files.map((f) => [f.path, patchLines(f.patch ?? "")] as const),
  );
  return notes.filter((n) => !lines.get(n.path)?.some((l) => isOn(n, l)));
}

function Changes(props: { threadId: number; send: (text: string) => void }) {
  const { threadId, send } = props;
  const [since, setSince] = useState<Since>("start");
  const { data, error, reload } = useChanges(threadId, since, true);
  const notes = useNotes(threadId);
  const covers = useMedia(COVERS);
  const lost = data ? strays(notes, data.files) : [];
  const review = useReview(threadId);
  // a line that was changed since is settled, or is for the next review
  const moved = data ? strays(review.marks, data.files) : review.marks;
  const found = review.marks.filter((m) => !moved.includes(m));
  const submit = () => {
    send(askFor(notes));
    setNotes(threadId, []);
    if (covers) closeChanges();
  };
  return (
    <Drawer
      title={t("changes.title")}
      size="wide"
      onClose={closeChanges}
      foot={
        notes.length > 0 ? (
          <>
            <span className="sub">
              {t("changes.count", { n: notes.length })}
            </span>
            <Button variant="primary" onClick={submit}>
              {t("changes.send", { n: notes.length })}
            </Button>
          </>
        ) : undefined
      }
    >
      <div className="changes">
        <RepoBar threadId={threadId} />
        <div className="changes-top">
          <Segmented<Since>
            label={t("changes.which")}
            value={since}
            options={[
              { value: "start", label: t("changes.start") },
              { value: "turn", label: t("changes.turn") },
            ]}
            onChange={setSince}
          />
          {data?.files.length ? <Sum {...data} /> : null}
        </div>
        {found.length > 0 ? (
          <div className="changes-found">
            <span>{t("changes.foundSum", { n: found.length })}</span>
            <Button size="sm" onClick={() => review.accept(found)}>
              {t("changes.fixAll")}
            </Button>
          </div>
        ) : null}
        {lost.length > 0 ? (
          <div>
            <p className="sub">{t("changes.moved")}</p>
            {lost.map((n) => (
              <NoteShown
                key={`${n.path}:${n.gone}:${n.no}:${n.code}`}
                note={n}
                place
                remove={() => putNote(threadId, { ...n, text: "" })}
              />
            ))}
          </div>
        ) : null}
        {error ? (
          <ErrorNote
            text={t("changes.failed", { why: error })}
            retry={reload}
          />
        ) : !data ? (
          <Skeleton />
        ) : data.files.length === 0 ? (
          <p className="sub">
            {t(since === "turn" ? "changes.noneTurn" : "changes.none")}
          </p>
        ) : (
          data.files.map((f, i) => (
            <FileChange
              key={`${since}:${f.path}`}
              file={f}
              threadId={threadId}
              review={{ ...review, marks: found }}
              defaultOpen={i < OPEN && f.added + f.removed <= LONG}
            />
          ))
        )}
        {data && data.more > 0 ? (
          <p className="sub">{t("changes.more", { n: data.more })}</p>
        ) : null}
      </div>
    </Drawer>
  );
}

function Sum({ files, more }: { files: ChangedFile[]; more: number }) {
  return (
    <span className="changes-sum">
      {t("changes.sum", { n: files.length + more })}
      <Counts
        added={files.reduce((n, f) => n + f.added, 0)}
        removed={files.reduce((n, f) => n + f.removed, 0)}
      />
    </span>
  );
}
