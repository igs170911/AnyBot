import { useCallback, useEffect, useState } from "react";
import { onServerEvent } from "./eventStream";
import { screenLiveApi, type ThreadScreen } from "./screenLive";

/**
 * The machine whose screen this conversation has now and whether the person drives it. Asked again
 * when `key` changes (a new step) and whenever someone takes or gives back a screen.
 */
export function useThreadScreen(
  threadId: number | null,
  key: string | null,
): ThreadScreen | null {
  const [info, setInfo] = useState<ThreadScreen | null>(null);
  const load = useCallback(
    (_asked: string | null) => {
      if (threadId === null) return Promise.resolve();
      return screenLiveApi
        .ofThread(threadId)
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
        if (e.kind === "screen.taken" || e.kind === "screen.given_back")
          void load(null);
      }),
    [load],
  );
  return info;
}
