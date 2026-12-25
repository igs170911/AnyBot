import { useCallback, useEffect, useRef, useState } from "react";
import { type Pull, type RepoState, repoApi } from "../../../lib/api/repo";
import { useWhenChanged } from "./useChanges";

/** How often the checks of a pull request are asked for while they run. */
export const CHECKS_MS = 30_000;

/** Whether what is said about the pull request may still change by itself. */
function moving(p: Pull | null): boolean {
  if (p?.state !== "open") return false;
  const { passed, failed, pending } = p.checks;
  // none at all: they may not have begun
  return pending > 0 || passed + failed === 0;
}

/**
 * The project's repository and the pull request of its branch. Read again when the files
 * change, after `reload`, and while checks run. `repo` stays null when there is no git.
 */
export function useRepo(threadId: number) {
  const [repo, setRepo] = useState<RepoState | null>(null);
  const [pull, setPull] = useState<Pull | null>(null);
  const ticket = useRef(0);
  const read = useCallback(async () => {
    const mine = ++ticket.current;
    try {
      const now = await repoApi.state(threadId);
      if (mine !== ticket.current) return;
      setRepo(now);
      const there = now.github ? await repoApi.pull(threadId) : null;
      if (mine !== ticket.current) return;
      // only trying to open one says why it did not work: that stays until there is one
      setPull((was) =>
        there?.number === null && was?.url === there.url
          ? { ...there, why: there.why || was.why }
          : there,
      );
    } catch {
      // no git here, or it did not answer: what was last known stays
    }
  }, [threadId]);
  useEffect(() => {
    void read();
    return () => {
      ticket.current++;
    };
  }, [read]);
  useWhenChanged(threadId, true, read);
  const wait = moving(pull);
  useEffect(() => {
    if (!wait) return;
    const timer = window.setInterval(() => void read(), CHECKS_MS);
    return () => window.clearInterval(timer);
  }, [wait, read]);
  return { repo, pull, setPull, reload: read };
}
