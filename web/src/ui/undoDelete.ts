import { t } from "../i18n";
import { api } from "../lib/api";
import { flowsApi } from "../lib/api/flows";
import { memoryApi } from "../lib/memoryApi";
import { reasonOf, toast } from "./toastStore";

/** Where the page goes on after a delete, and after it was taken back. */
export type AfterDelete = { gone?: () => void; back?: () => void };

/**
 * Delete something that can be taken back: right away, without asking, then
 * 「已刪除「…」　復原」. What cannot be taken back asks first instead
 * (docs/UI.md, section 4).
 */
export async function undoDelete({
  name,
  remove,
  restore,
  gone,
  back,
}: {
  name: string;
  remove: () => Promise<unknown>;
  restore: () => Promise<unknown>;
} & AfterDelete): Promise<void> {
  const again = async () => {
    try {
      await remove();
    } catch (e) {
      const text = t("ui.toast.deleteFailed", { name, reason: reasonOf(e) });
      toast.problem(text, () => void again());
      return;
    }
    gone?.();
    toast.undoable(t("ui.toast.deleted", { name }), () => void undo());
  };
  const undo = async () => {
    try {
      await restore();
    } catch (e) {
      const text = t("ui.toast.undoFailed", { name, reason: reasonOf(e) });
      toast.problem(text, () => void undo());
      return;
    }
    back?.();
  };
  await again();
}

type Named = { id: number; name: string };
type Titled = { id: number; title: string };

export const deleteBot = ({ id, name }: Named, after: AfterDelete) =>
  undoDelete({
    name,
    remove: () => api.deleteBot(id),
    restore: () => api.restoreBot(id),
    ...after,
  });

export const deleteFlow = ({ id, name }: Named, after: AfterDelete) =>
  undoDelete({
    name,
    remove: () => flowsApi.deleteFlow(id),
    restore: () => flowsApi.restoreFlow(id),
    ...after,
  });

export const deleteNote = ({ id, title }: Titled, after: AfterDelete) =>
  undoDelete({
    name: title,
    remove: () => memoryApi.remove(id),
    restore: () => memoryApi.restore(id),
    ...after,
  });

export const deleteSkill = ({ id, name }: Named, after: AfterDelete) =>
  undoDelete({
    name,
    remove: () => api.deleteSkill(id),
    restore: () => api.undeleteSkill(id),
    ...after,
  });

export const deleteThread = ({ id, title }: Titled, after: AfterDelete) =>
  undoDelete({
    name: title,
    remove: () => api.deleteThread(id),
    restore: () => api.undeleteThread(id),
    ...after,
  });

export const deleteService = ({ id, name }: Named, after: AfterDelete) =>
  undoDelete({
    name,
    remove: () => api.deleteProvider(id),
    restore: () => api.restoreProvider(id),
    ...after,
  });
