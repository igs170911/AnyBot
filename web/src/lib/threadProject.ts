import { useEffect, useState } from "react";
import { api } from "./api";

/** Asked at the same moment by several parts of the page: one request. */
const asking = new Map<number, Promise<string | null>>();

function projectOf(threadId: number): Promise<string | null> {
  const now = asking.get(threadId);
  if (now) return now;
  const p = api
    .threadById(threadId)
    .then((x) => x.project)
    .catch(() => null)
    .finally(() => asking.delete(threadId));
  asking.set(threadId, p);
  return p;
}

/** The project a conversation works in: null is none, undefined is not known yet. */
export function useThreadProject(
  threadId: number | null,
): string | null | undefined {
  const [project, setProject] = useState<string | null>();
  useEffect(() => {
    setProject(threadId === null ? null : undefined);
    if (threadId === null) return;
    let alive = true;
    void projectOf(threadId).then((p) => alive && setProject(p));
    return () => {
      alive = false;
    };
  }, [threadId]);
  return project;
}
