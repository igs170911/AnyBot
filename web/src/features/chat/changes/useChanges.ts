import { useCallback, useEffect, useRef, useState } from "react";
import { ApiError } from "../../../lib/api";
import {
  changesApi,
  type ProjectChanges,
  type Since,
} from "../../../lib/api/changes";
import { onServerEvent } from "../../../lib/eventStream";
import { reasonOf } from "../../../ui/toastStore";

/** A Bot at work changes files one after the other: read again once it pauses. */
const PAUSE_MS = 800;

export type Loaded = {
  data?: ProjectChanges;
  /** Why it could not be read. */
  error?: string;
};

const NOTHING: ProjectChanges = { files: [], more: 0 };

/** Call `read` when a turn ends or files were put back; `live` also while one works. */
export function useWhenChanged(
  threadId: number | null,
  live: boolean,
  read: () => void,
) {
  useEffect(() => {
    if (threadId === null) return;
    let timer: number | undefined;
    const off = onServerEvent((ev) => {
      if (ev.thread_id !== threadId) return;
      const ended =
        ev.kind === "project.restored" ||
        (ev.kind === "project.kept" &&
          (ev.body as { at?: string }).at === "end");
      if (!ended && !(live && ev.kind === "tool.finished")) return;
      window.clearTimeout(timer);
      if (ended) read();
      else timer = window.setTimeout(read, PAUSE_MS);
    });
    return () => {
      window.clearTimeout(timer);
      off();
    };
  }, [threadId, live, read]);
}

/** What the conversation changed, read again when a turn ends or files were put back; `live` also while one works. */
export function useChanges(
  threadId: number | null,
  since: Since,
  live: boolean,
): Loaded & { reload: () => void } {
  const [got, setGot] = useState<Loaded>({});
  // only the newest request may say what is shown
  const ticket = useRef(0);
  const read = useCallback(() => {
    const mine = ++ticket.current;
    if (threadId === null) return;
    changesApi
      .changes(threadId, since)
      .then((data) => mine === ticket.current && setGot({ data }))
      .catch((e) => {
        if (mine !== ticket.current) return;
        // no turn has run yet: nothing changed
        const fresh = e instanceof ApiError && e.code === "project_not_kept";
        setGot(fresh ? { data: NOTHING } : { error: reasonOf(e) });
      });
  }, [threadId, since]);
  useEffect(() => {
    setGot({});
    read();
    return () => {
      ticket.current++;
    };
  }, [read]);
  useWhenChanged(threadId, live, read);
  return { ...got, reload: read };
}
