import { useCallback, useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { t, useT } from "../i18n";
import { ApiError } from "../lib/api";
import { memoryApi } from "../lib/memoryApi";
import { Dialog } from "./Dialog";
import { ErrorNote } from "./ErrorNote";
import { NoteEditor } from "./NoteEditor";
import { useNoteEdit } from "./useNoteEdit";

/**
 * Edit the text of one note (the same from the chat's 「用了 N 段記憶」 and the
 * memory page). It reads the note when it opens; 「儲存」 writes a new version.
 */
export function NoteEditDialog({
  id,
  title,
  onClose,
  onSaved,
}: {
  id: number;
  title: string;
  onClose: () => void;
  onSaved?: () => void;
}) {
  useT();
  const [problem, setProblem] = useState<"gone" | "failed" | null>(null);
  const edit = useNoteEdit(id, () => {
    onSaved?.();
    onClose();
  });
  const start = useRef(edit.start);
  start.current = edit.start;
  const open = useRef(true);
  const load = useCallback(() => {
    setProblem(null);
    memoryApi.note(id).then(
      (d) => open.current && start.current(d.note),
      (e: unknown) =>
        open.current &&
        setProblem(
          e instanceof ApiError && e.status === 404 ? "gone" : "failed",
        ),
    );
  }, [id]);
  useEffect(() => {
    open.current = true;
    load();
    return () => {
      open.current = false;
    };
  }, [load]);
  return createPortal(
    <Dialog
      title={t("memory.editTitle", { title })}
      onClose={onClose}
      confirm={{
        label: t(edit.latest === null ? "memory.save" : "memory.conflict.mine"),
        onClick: () => void edit.save(),
        disabled: edit.text === null || edit.busy,
      }}
    >
      {problem === "gone" ? (
        <p className="sub">{t("memory.note.gone")}</p>
      ) : problem ? (
        <ErrorNote text={t("memory.note.loadFailed")} retry={load} />
      ) : (
        <NoteEditor edit={edit} rows={8} />
      )}
    </Dialog>,
    document.body,
  );
}
