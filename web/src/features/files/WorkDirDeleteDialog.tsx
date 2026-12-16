import { useState } from "react";
import { useT } from "../../i18n";
import { activityApi, type DeleteResult } from "../../lib/activityApi";
import { Dialog } from "../../ui/Dialog";
import { reasonOf, toast } from "../../ui/toastStore";

/** Names listed in the question before 「等 N 個」. */
const SHOWN = 5;

/** The last yes before work-folder items are gone for good (no bin). */
export function WorkDirDeleteDialog({
  bot,
  machine,
  items,
  onClose,
  onDone,
}: {
  bot: number;
  machine: string;
  /** Paths below the work folder, with whether each is a folder. */
  items: { path: string; name: string; dir: boolean }[];
  onClose: () => void;
  /** The paths that went, once the server has answered. */
  onDone: (gone: string[]) => void;
}) {
  const t = useT();
  const [busy, setBusy] = useState(false);
  async function remove() {
    setBusy(true);
    let results: DeleteResult[] = [];
    try {
      results = (
        await activityApi.workdirDelete(
          bot,
          items.map((i) => i.path),
          machine,
        )
      ).results;
    } catch (e) {
      toast.failed(reasonOf(e));
    }
    const gone = results.filter((r) => r.ok).map((r) => r.path);
    const stayed = items.filter((i) => !gone.includes(i.path));
    if (gone.length > 0)
      toast.done(t("outputs.work.deleted", { n: gone.length }));
    if (gone.length > 0 && stayed.length > 0)
      toast.failed(
        t("outputs.work.notDeleted", {
          names: stayed.map((i) => i.name).join(", "),
        }),
      );
    setBusy(false);
    onDone(gone);
  }
  const first = items[0];
  const title =
    items.length === 1 && first
      ? t("outputs.work.confirmOne", { name: first.name })
      : t("outputs.work.confirmTitle", { n: items.length });
  return (
    <Dialog
      title={title}
      onClose={onClose}
      confirm={{
        label: t("outputs.work.deleteSelected"),
        variant: "danger",
        disabled: busy,
        onClick: () => void remove(),
      }}
    >
      {items.length > 1 ? (
        <ul>
          {items.slice(0, SHOWN).map((i) => (
            <li key={i.path}>{i.name}</li>
          ))}
          {items.length > SHOWN ? (
            <li>
              {t("outputs.work.confirmMore", {
                n: items.length - SHOWN,
              })}
            </li>
          ) : null}
        </ul>
      ) : null}
      <p>{t("outputs.work.confirmBody")}</p>
      {items.some((i) => i.dir) ? (
        <p>{t("outputs.work.confirmFolder")}</p>
      ) : null}
    </Dialog>
  );
}
