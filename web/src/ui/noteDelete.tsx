import { type ReactNode, useState } from "react";
import { createPortal } from "react-dom";
import { t } from "../i18n";
import { memoryApi } from "../lib/memoryApi";
import { Dialog } from "./Dialog";
import { reasonOf, toast } from "./toastStore";

/**
 * Deleting a note, the same from the chat and the memory page: ask, delete,
 * then 「已刪除「…」　復原」 (30 days in Recently deleted). Put `dialog`
 * somewhere in the tree.
 */
export function useNoteDelete(done: { changed: () => void }): {
  ask: (note: { id: number; title: string }) => void;
  dialog: ReactNode;
} {
  const [asking, setAsking] = useState<{ id: number; title: string } | null>(
    null,
  );
  const confirm = async (n: { id: number; title: string }) => {
    setAsking(null);
    try {
      await memoryApi.remove(n.id);
    } catch (e) {
      toast.failed(reasonOf(e));
      return;
    }
    done.changed();
    toast.undoable(t("memory.deleted", { title: n.title }), () => {
      memoryApi
        .restore(n.id)
        .then(done.changed)
        .catch(() => toast.failed(t("memory.restoreFailed")));
    });
  };
  const dialog = asking
    ? createPortal(
        <Dialog
          title={t("memory.deleteAsk", { title: asking.title })}
          label={t("memory.delete")}
          onClose={() => setAsking(null)}
          confirm={{
            label: t("memory.delete"),
            variant: "danger",
            onClick: () => void confirm(asking),
          }}
        >
          <p className="sub">{t("memory.deleteBody")}</p>
        </Dialog>,
        document.body,
      )
    : null;
  return { ask: setAsking, dialog };
}
