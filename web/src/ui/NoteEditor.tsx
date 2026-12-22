import { useT } from "../i18n";
import { isEscape } from "../lib/ime";
import { Disclosure } from "./Disclosure";
import { Note } from "./Note";
import { TextArea } from "./TextArea";
import type { NoteEditing } from "./useNoteEdit";

/**
 * The box to edit a note's text. When somebody else saved the note meanwhile it
 * says so and offers their text to look at; the save button beside it is then
 * labelled 「還是存我的」 (`memory.conflict.mine`).
 */
export function NoteEditor({
  edit,
  rows,
  onLeave,
  onGiveUp,
}: {
  edit: Pick<NoteEditing, "text" | "latest" | "busy" | "type">;
  rows: number;
  /** The cursor left the box (not when the whole window lost the focus). */
  onLeave?: () => void;
  /** Esc in the box. */
  onGiveUp?: () => void;
}) {
  const t = useT();
  return (
    <>
      {edit.latest !== null ? (
        <>
          <Note>{t("memory.conflict.changed")}</Note>
          <Disclosure title={t("memory.conflict.look")}>
            <TextArea
              aria-label={t("memory.conflict.latest")}
              rows={rows}
              value={edit.latest}
              readOnly
            />
          </Disclosure>
          <p className="sub">{t("memory.conflict.yours")}</p>
        </>
      ) : null}
      <TextArea
        aria-label={t("memory.note.body")}
        rows={rows}
        value={edit.text ?? ""}
        disabled={edit.text === null}
        readOnly={edit.busy}
        autoFocus={onLeave !== undefined}
        onChange={(e) => edit.type(e.target.value)}
        onBlur={() => document.hasFocus() && onLeave?.()}
        onKeyDown={(e) => isEscape(e) && onGiveUp?.()}
      />
    </>
  );
}
