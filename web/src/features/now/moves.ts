import { t } from "../../i18n";
import { api } from "../../lib/api";
import type { NowThread, NowTodo } from "../../lib/api/now";
import { refreshNow } from "../../lib/nowStore";
import { plainText } from "../../lib/plainText";
import { reasonOf, toast } from "../../ui/toastStore";
import { deleteThread } from "../../ui/undoDelete";

/** Do it, say why when it did not work, and read the page again either way. */
export async function act(run: () => Promise<unknown>) {
  try {
    await run();
  } catch (e) {
    toast.problem(reasonOf(e));
  }
  await refreshNow();
}

/** What a row is called: the conversation's name, or the start of what was asked. */
export const nameOf = (th: { title: string; text: string }) =>
  plainText(th.title || th.text);

/** 還沒做 → 正在做: send the draft. */
export const begin = (item: NowTodo) =>
  act(async () => {
    // the words may have been changed in the chat since the list was read
    const words = await api.draft(item.thread_id);
    if (words.trim() === "") return;
    // two windows, or a second press: the same work begins once
    const once = `todo-${item.thread_id}-${item.changed_ms}`;
    await api.sendMessage(item.thread_id, once, words, "queue");
    // it has begun; words left in the box are no reason to say it did not
    await api.saveDraft(item.thread_id, "").catch(() => {});
  });

/** 正在做 → 還沒做: stop, with words in the box that pick it up again. */
export const putBack = (item: NowThread) =>
  act(async () => {
    const id = item.thread_id;
    const had = await api.draft(id);
    const words = had.trim() ? had : t("now.carryOn");
    // before the stop, whose event makes every window read the list again
    await api.saveDraft(id, words);
    let result: Awaited<ReturnType<typeof api.stopThread>>;
    try {
      result = await api.stopThread(id);
    } catch (e) {
      if (words !== had) await api.saveDraft(id, had).catch(() => {});
      throw e;
    }
    const { stopped, returned } = result;
    // it ended by itself a moment before
    if (!stopped) await api.saveDraft(id, had);
    else if (returned.length > 0)
      await api.saveDraft(id, [words, ...returned].join("\n\n"));
  });

/** Off the page: the conversation goes to the archive, 「復原」 brings it back. */
export const finish = (item: NowThread | NowTodo) =>
  act(async () => {
    const keep = (archived: boolean) =>
      api.updateThread(item.thread_id, { archived });
    await keep(true);
    toast.undoable(
      t("now.finished", { name: nameOf(item) }),
      () => void act(() => keep(false)),
    );
  });

/** Work that never began: there is nothing to keep. */
export const discard = (item: NowTodo) =>
  deleteThread(
    { id: item.thread_id, title: nameOf(item) },
    { gone: () => void refreshNow(), back: () => void refreshNow() },
  );
