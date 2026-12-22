import { useT } from "../i18n";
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
}: {
  edit: Pick<NoteEditing, "text" | "latest" | "busy" | "type">;
  rows: number;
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
        onChange={(e) => edit.type(e.target.value)}
      />
    </>
  );
}
