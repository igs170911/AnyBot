import { useCallback, useEffect, useRef } from "react";
import type { LiveInput } from "../../lib/liveInput";
import { reasonOf, toast } from "../../ui/toastStore";

/**
 * What the person does in a live view takes it over first (the Bot waits), once, and then goes on to the
 * page: the first input makes the take-over and the ones after it wait for it, so none makes another. A pointer
 * passing over is not that.
 */
export function useDrive(
  taken: boolean,
  take: () => Promise<unknown>,
  send: (input: LiveInput) => void,
) {
  const taking = useRef<Promise<unknown> | null>(null);
  useEffect(() => {
    if (!taken) taking.current = null;
  }, [taken]);
  return useCallback(
    (input: LiveInput) => {
      if (taken) return send(input);
      if (!taking.current) {
        if (input.type === "move" || input.type === "held") return;
        taking.current = take().catch((err) => {
          taking.current = null;
          toast.failed(reasonOf(err));
          throw err;
        });
      }
      taking.current.then(() => send(input)).catch(() => undefined);
    },
    [taken, take, send],
  );
}
