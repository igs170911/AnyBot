import { useCallback, useEffect, useRef, useState } from "react";
import { type Calendar, scheduleApi } from "../../lib/api/schedule";
import { onServerEvent } from "../../lib/eventStream";

/** Why a request failed, in words. */
export function failText(e: unknown): string {
  return e instanceof Error ? e.message : String(e);
}

/**
 * The calendar of [from, to): read once, and again whenever a workflow
 * changes, runs, misses a time or is paused — in this tab or another.
 */
export function useCalendar(from: number, to: number, revision = 0) {
  const [cal, setCal] = useState<Calendar | null>(null);
  const [error, setError] = useState("");
  const asked = useRef(0);
  const load = useCallback(async () => {
    const n = ++asked.current;
    try {
      const got = await scheduleApi.calendar(from, to - 1);
      if (n === asked.current) {
        setCal(got);
        setError("");
      }
    } catch (e) {
      if (n === asked.current) setError(failText(e));
    }
  }, [from, to]);
  useEffect(() => {
    void revision;
    void load();
    return onServerEvent((e) => {
      if (e.kind.startsWith("flow.")) void load();
    });
  }, [load, revision]);
  return { cal, error, reload: load };
}
