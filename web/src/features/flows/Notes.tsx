import { memo } from "react";
import { useT } from "../../i18n";
import type { FlowNote, NodeId } from "../../lib/api/flows";
import { isEscape } from "../../lib/ime";
import { TextArea } from "../../ui/TextArea";
import { noteColor, strokePoints } from "./noteDraw";

/** One note on the board; a sticky or words being edited show a text box (FR-wf-14). */
const Note = memo(function Note({
  note,
  selected,
  editing,
  hit,
  lit,
  setText,
  done,
}: {
  note: FlowNote;
  selected: boolean;
  editing: boolean;
  hit: boolean;
  lit: boolean;
  setText: (id: NodeId, text: string) => void;
  done: () => void;
}) {
  const t = useT();
  const color = noteColor(note);
  const cls = `fl-note ${note.kind}${selected ? " sel" : ""}${hit ? " hit" : ""}${lit ? " lit" : ""}`;
  const pos = {
    left: note.x,
    top: note.y,
    width: note.w,
    height: note.h,
  };
  if (note.kind === "pen")
    return (
      <svg
        className={cls}
        data-note={note.id}
        style={pos}
        overflow="visible"
        aria-label={t("flows.note.pen")}
        role="img"
      >
        <polyline
          points={strokePoints(note.points)}
          style={{ stroke: color }}
        />
      </svg>
    );
  if (note.kind === "shape")
    return (
      <div
        className={cls}
        data-note={note.id}
        style={{ ...pos, borderColor: color }}
        role="img"
        aria-label={t("flows.note.shape")}
      />
    );
  const style =
    note.kind === "sticky" ? { ...pos, background: color } : { ...pos, color };
  return (
    <div className={cls} data-note={note.id} style={style}>
      {editing ? (
        <TextArea
          aria-label={t("flows.note.text")}
          className="fl-note-edit"
          autoFocus
          value={note.text}
          onChange={(e) => setText(note.id, e.target.value)}
          onBlur={done}
          onKeyDown={(e) => {
            if (isEscape(e)) done();
          }}
          onPointerDown={(e) => e.stopPropagation()}
        />
      ) : (
        <p className="fl-note-text">{note.text}</p>
      )}
      {note.kind === "sticky" && note.author ? (
        <span className="fl-note-by">
          {t("flows.note.by", { name: note.author })}
        </span>
      ) : null}
    </div>
  );
});

/** Every note, under the cards. */
export function Notes({
  notes,
  selected,
  editing,
  hits,
  lit,
  setText,
  done,
}: {
  notes: FlowNote[];
  selected: NodeId | null;
  editing: NodeId | null;
  hits?: Set<NodeId>;
  lit?: Set<NodeId>;
  setText: (id: NodeId, text: string) => void;
  done: () => void;
}) {
  return (
    <>
      {notes.map((n) => (
        <Note
          key={n.id}
          note={n}
          selected={selected === n.id}
          editing={editing === n.id}
          hit={hits?.has(n.id) ?? false}
          lit={lit?.has(n.id) ?? false}
          setText={setText}
          done={done}
        />
      ))}
    </>
  );
}
