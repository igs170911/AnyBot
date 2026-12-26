import { ChevronDown, ChevronRight } from "lucide-react";
import { Fragment, useMemo, useState } from "react";
import { t } from "../../../i18n";
import type { ChangedFile } from "../../../lib/api/changes";
import { RowButton } from "../../../ui/RowButton";
import { Counts } from "./Counts";
import { MarkShown, NoteEditor, NoteShown } from "./NoteBox";
import { isOn, type LineNote, placeOf, putNote, useNotes } from "./notes";
import { type PatchLine, patchLines } from "./patch";
import type { Review } from "./useReview";

const SIGN = { add: "+", del: "−", same: " ", gap: "" };

function what(f: ChangedFile): string | null {
  if (f.how === "added") return t("changes.added");
  if (f.how === "deleted") return t("changes.deleted");
  return f.was ? t("changes.renamed", { was: f.was }) : null;
}

/** One changed file: its name and counts, and under them the lines; a press on a line writes a note about it. */
export function FileChange(props: {
  file: ChangedFile;
  threadId: number;
  defaultOpen: boolean;
  review: Review;
}) {
  const { file, threadId, review } = props;
  const [chosen, setOpen] = useState<boolean>();
  const marked = review.marks.some((m) => m.path === file.path);
  const open = chosen ?? (props.defaultOpen || marked);
  const Chevron = open ? ChevronDown : ChevronRight;
  const more = what(file);
  return (
    <section className="change" aria-label={file.path}>
      <RowButton
        className="change-head"
        aria-expanded={open}
        onClick={() => setOpen(!open)}
      >
        <Chevron size={16} aria-hidden="true" />
        <b>{file.path}</b>
        {more ? <span className="change-how">{more}</span> : null}
        <Counts added={file.added} removed={file.removed} />
      </RowButton>
      {open ? <Lines file={file} threadId={threadId} review={review} /> : null}
    </section>
  );
}

function Lines(props: { file: ChangedFile; threadId: number; review: Review }) {
  const { file, threadId, review } = props;
  const lines = useMemo(
    () => (file.patch === null ? null : patchLines(file.patch)),
    [file.patch],
  );
  const notes = useNotes(threadId).filter((n) => n.path === file.path);
  const marks = review.marks.filter((m) => m.path === file.path);
  const [writing, setWriting] = useState<string | null>(null);
  if (!lines) return <p className="change-none">{t("changes.noText")}</p>;
  return (
    <div className="change-lines">
      {lines.map((line) => {
        const key = `${line.kind}:${line.no}`;
        if (line.kind === "gap")
          return (
            <div key={key} className="change-gap" title={t("changes.skipped")}>
              ⋯
            </div>
          );
        const note = notes.find((n) => isOn(n, line));
        const mark = marks.find((m) => isOn(m, line));
        return (
          <Fragment key={key}>
            <Line line={line} path={file.path} write={() => setWriting(key)} />
            {mark ? (
              <MarkShown
                mark={mark}
                accept={() => review.accept([mark])}
                drop={() => review.drop([mark])}
              />
            ) : null}
            {writing === key ? (
              <NoteEditor
                note={note ?? blank(file.path, line)}
                close={() => setWriting(null)}
                save={(text) => {
                  putNote(threadId, { ...blank(file.path, line), text });
                  setWriting(null);
                }}
              />
            ) : note ? (
              <NoteShown
                note={note}
                edit={() => setWriting(key)}
                remove={() => putNote(threadId, { ...note, text: "" })}
              />
            ) : null}
          </Fragment>
        );
      })}
    </div>
  );
}

const blank = (path: string, line: PatchLine): LineNote => ({
  path,
  gone: line.kind === "del",
  no: line.no,
  code: line.text,
  text: "",
});

function Line(props: { line: PatchLine; path: string; write: () => void }) {
  const { line, path, write } = props;
  const place = placeOf({ path, gone: line.kind === "del", no: line.no });
  return (
    <div className="change-line" data-kind={line.kind}>
      <RowButton
        className="change-no"
        aria-label={t("changes.noteOn", { line: place })}
        onClick={write}
      >
        {line.no}
      </RowButton>
      <span className="change-sign" aria-hidden="true">
        {SIGN[line.kind]}
      </span>
      <code>{line.text}</code>
    </div>
  );
}
