import { Pencil, Trash2 } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { t } from "../../../i18n";
import type { ReviewMark } from "../../../lib/api/changes";
import { isEnter, isEscape } from "../../../lib/ime";
import { Button } from "../../../ui/Button";
import { IconButton } from "../../../ui/IconButton";
import { TextArea } from "../../../ui/TextArea";
import { type LineNote, placeOf } from "./notes";

/** Where a note on one line is written. */
export function NoteEditor(props: {
  note: LineNote;
  save: (text: string) => void;
  close: () => void;
}) {
  const { note, save, close } = props;
  const [text, setText] = useState(note.text);
  const box = useRef<HTMLTextAreaElement>(null);
  useEffect(() => box.current?.focus(), []);
  return (
    <div className="line-note">
      <TextArea
        ref={box}
        rows={2}
        value={text}
        placeholder={t("changes.noteHint")}
        aria-label={t("changes.noteLabel", { line: placeOf(note) })}
        onChange={(e) => setText(e.target.value)}
        onKeyDown={(e) => {
          if (isEscape(e)) {
            // only this box, not the drawer around it
            e.stopPropagation();
            e.nativeEvent.stopImmediatePropagation();
            close();
          } else if (isEnter(e) && (e.ctrlKey || e.metaKey)) save(text);
        }}
      />
      <span className="line-note-do">
        <Button size="sm" onClick={close}>
          {t("common.cancel")}
        </Button>
        <Button
          size="sm"
          variant="primary"
          disabled={!text.trim()}
          onClick={() => save(text)}
        >
          {t("changes.save")}
        </Button>
      </span>
    </div>
  );
}

/** A note that waits to be sent. */
export function NoteShown(props: {
  note: LineNote;
  /** Say which line, when it is not drawn right under it. */
  place?: boolean;
  edit?: () => void;
  remove: () => void;
}) {
  const { note, place, edit, remove } = props;
  return (
    <div className="line-note shown">
      <span className="line-note-text">
        {place ? <b>{placeOf(note)}</b> : null}
        {note.text}
      </span>
      {edit ? (
        <IconButton icon={Pencil} label={t("changes.edit")} onClick={edit} />
      ) : null}
      <IconButton icon={Trash2} label={t("changes.remove")} onClick={remove} />
    </div>
  );
}

/** What `/review` says is wrong at a line: have it mended, or put it away. */
export function MarkShown(props: {
  mark: ReviewMark;
  accept: () => void;
  drop: () => void;
}) {
  return (
    <section
      className="line-note found"
      aria-label={t("changes.found", { line: placeOf(props.mark) })}
    >
      <span className="line-note-text">{props.mark.text}</span>
      <span className="line-note-do">
        <Button size="sm" onClick={props.drop}>
          {t("changes.markDrop")}
        </Button>
        <Button size="sm" onClick={props.accept}>
          {t("changes.markFix")}
        </Button>
      </span>
    </section>
  );
}
