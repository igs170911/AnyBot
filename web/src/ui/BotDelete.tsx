import { type ReactNode, useState } from "react";
import { createPortal } from "react-dom";
import { t, useT } from "../i18n";
import { api } from "../lib/api";
import { Button } from "./Button";
import { reasonOf, toast } from "./toastStore";

/** 「刪除 Ann？」 with how many conversations go with it. */
export function BotDeleteDialog({
  name,
  threads,
  cancel,
  confirm,
}: {
  name: string;
  threads: number;
  cancel: () => void;
  confirm: () => void;
}) {
  useT();
  return (
    <div className="overlay">
      <div className="dialog" role="dialog" aria-label={t("bots.delete")}>
        <h2>{t("bots.deleteAsk", { name })}</h2>
        <p className="sub">{t("bots.deleteBody", { n: threads })}</p>
        <div className="actions">
          <Button onClick={cancel}>{t("bots.cancel")}</Button>
          <Button variant="primary" onClick={confirm}>
            {t("bots.delete")}
          </Button>
        </div>
      </div>
    </div>
  );
}

type Asking = { id: number; name: string; threads: number };

/**
 * Deleting a Bot, the same from the manage page and the rail: ask with the
 * conversation count, delete, then 「已刪除 Ann　復原」. `ask` reads the count
 * when the caller does not have it; put `dialog` somewhere in the tree.
 */
export function useBotDelete(done: {
  deleted?: (id: number) => void;
  restored: (id: number) => void;
}): {
  ask: (bot: { id: number; name: string; threads?: number }) => void;
  dialog: ReactNode;
} {
  const [asking, setAsking] = useState<Asking | null>(null);
  const ask = (bot: { id: number; name: string; threads?: number }) => {
    const { id, name, threads } = bot;
    if (threads !== undefined) return setAsking({ id, name, threads });
    api
      .bot(id)
      .then((d) => setAsking({ id, name, threads: d.threads }))
      .catch((e: unknown) => toast.failed(reasonOf(e)));
  };
  const confirm = async (b: Asking) => {
    setAsking(null);
    try {
      await api.deleteBot(b.id);
    } catch {
      toast.failed(t("bots.deleteFailed"));
      return;
    }
    done.deleted?.(b.id);
    toast.undoable(t("bots.deleted", { name: b.name }), () => {
      api
        .restoreBot(b.id)
        .then(() => done.restored(b.id))
        .catch(() => toast.failed(t("bots.restoreFailed")));
    });
  };
  const dialog = asking
    ? createPortal(
        <BotDeleteDialog
          name={asking.name}
          threads={asking.threads}
          cancel={() => setAsking(null)}
          confirm={() => void confirm(asking)}
        />,
        document.body,
      )
    : null;
  return { ask, dialog };
}
