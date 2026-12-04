import { useCallback, useEffect, useState } from "react";
import { onServerEvent } from "./eventStream";
import { type ThreadLive, threadLiveApi } from "./threadLive";

/**
 * The Bot's picture in this conversation and whether the person drives it. Asked again when `key`
 * changes (a new step) and whenever someone takes or gives back a picture.
 */
export function useThreadLive(
  threadId: number | null,
  key: string | null,
): ThreadLive | null {
  const [info, setInfo] = useState<ThreadLive | null>(null);
  const load = useCallback(
    (_asked: string | null) => {
      if (threadId === null) return Promise.resolve();
      return threadLiveApi
        .get(threadId)
        .then(setInfo)
        .catch(() => undefined);
    },
    [threadId],
  );
  useEffect(() => {
    void load(key);
  }, [load, key]);
  useEffect(
    () =>
      onServerEvent((e) => {
        if (e.kind === "live.taken" || e.kind === "live.given_back")
          void load(null);
        // the Bot began to use its browser or the screen: which one it used last may have changed
        if (e.kind === "tool.call" && e.thread_id === threadId) {
          const name = (e.body as { name?: string }).name;
          if (name === "browser" || name === "computer") void load(null);
        }
      }),
    [load, threadId],
  );
  return info;
}
