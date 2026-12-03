import { useEffect, useState } from "react";
import { createPortal } from "react-dom";
import { t, useT } from "../i18n";
import { memoryApi } from "../lib/memoryApi";
import { Dialog } from "./Dialog";
import { TextArea } from "./TextArea";
import { saving } from "./toastStore";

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
  const [body, setBody] = useState<string | null>(null);
  const [failed, setFailed] = useState(false);
  useEffect(() => {
    let live = true;
    memoryApi
      .note(id)
      .then((d) => live && setBody(d.note.body))
      .catch(() => live && setFailed(true));
    return () => {
      live = false;
    };
  }, [id]);
  const save = async () => {
    if (body === null) return;
    const done = await saving(() => memoryApi.update(id, { body }));
    if (!done) return;
    onSaved?.();
    onClose();
  };
  return createPortal(
    <Dialog
      title={t("memory.editTitle", { title })}
      onClose={onClose}
      confirm={{
        label: t("memory.save"),
        onClick: () => void save(),
        disabled: body === null,
      }}
    >
      {failed ? (
        <p className="sub">{t("memory.note.gone")}</p>
      ) : (
        <TextArea
          aria-label={t("memory.note.body")}
          rows={8}
          value={body ?? ""}
          disabled={body === null}
          onChange={(e) => setBody(e.target.value)}
        />
      )}
    </Dialog>,
    document.body,
  );
}
