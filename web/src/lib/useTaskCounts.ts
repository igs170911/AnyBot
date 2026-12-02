/** How many tasks wait for you and how many run, kept fresh from the event stream. */
import { useEffect, useState } from "react";
import { activityApi } from "./activityApi";
import { onServerEvent } from "./eventStream";

const WATCHED = /^(chat\.user|turn\.|gate\.|loop\.)/;

export function useTaskCounts(): { waiting: number; running: number } {
  const [counts, setCounts] = useState({ waiting: 0, running: 0 });
  useEffect(() => {
    let live = true;
    let timer = 0;
    const ask = () =>
      activityApi
        .taskCounts()
        .then((c) => live && setCounts(c))
        .catch(() => undefined);
    void ask();
    const off = onServerEvent((e) => {
      if (!WATCHED.test(e.kind)) return;
      window.clearTimeout(timer);
      timer = window.setTimeout(() => void ask(), 300);
    });
    return () => {
      live = false;
      off();
      window.clearTimeout(timer);
    };
  }, []);
  return counts;
}
