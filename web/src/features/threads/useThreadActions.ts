import { useState } from "react";
import { t } from "../../i18n";
import { api, type ChatThread } from "../../lib/api";
import { go } from "../../lib/router";
import { deleteThread } from "../../ui/undoDelete";
import type { ThreadActions } from "./ThreadItem";
import { titleOf } from "./threadState";

/** Make a new conversation for the Bot and open it. */
export async function startThread(botId: number) {
  const t = await api.createThread(botId);
  go(`#/chat/${botId}/${t.id}`);
}

/**
 * What the rows of the conversation list can do (rename, archive, restore,
 * delete); `refresh` runs after each so the lists show the result.
 */
export function useThreadActions(
  botId: number,
  current: number | undefined,
  refresh: () => Promise<unknown>,
) {
  const [problem, setProblem] = useState("");
  const leave = (t: ChatThread) => {
    if (t.id === current) go(`#/chat/${botId}`);
  };
  const attempt = async (f: () => Promise<unknown>) => {
    setProblem("");
    try {
      await f();
      await refresh();
    } catch (e) {
      setProblem(e instanceof Error ? e.message : t("threads.failed"));
    }
  };
  const actions: ThreadActions = {
    rename: (t, title) => void attempt(() => api.updateThread(t.id, { title })),
    archive: (t) =>
      void attempt(async () => {
        await api.updateThread(t.id, { archived: true });
        leave(t);
      }),
    restore: (t) =>
      void attempt(() => api.updateThread(t.id, { archived: false })),
    remove: (t) =>
      void deleteThread(
        { id: t.id, title: titleOf(t) },
        {
          gone: () => {
            leave(t);
            void refresh();
          },
          back: () => {
            if (t.id === current) go(`#/chat/${botId}/${t.id}`);
            void refresh();
          },
        },
      ),
  };
  return { actions, attempt, problem };
}
