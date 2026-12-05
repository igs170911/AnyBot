import { useEffect, useState } from "react";
import { reasonOf } from "../ui/toastStore";
import { type Rule, scheduleApi } from "./api/schedule";

/** How long typing settles before the next time is asked for. */
const SETTLE_MS = 250;

/**
 * When `rule` runs next, asked of the server (the same sums as the timer,
 * wiki 17 FR-sch-15), or what is wrong with it; `null` rule asks nothing.
 */
export function useNextTime(rule: Rule | null): {
  next: number | null;
  wrong: string;
} {
  const [next, setNext] = useState<number | null>(null);
  const [wrong, setWrong] = useState("");
  const key = rule ? JSON.stringify(rule) : "";
  useEffect(() => {
    if (!key) return;
    let live = true;
    const id = window.setTimeout(() => {
      const show = (ms: number | null, why: string) => {
        if (!live) return;
        setNext(ms);
        setWrong(why);
      };
      scheduleApi
        .next(JSON.parse(key))
        .then((ms) => show(ms, ""))
        .catch((e) => show(null, reasonOf(e)));
    }, SETTLE_MS);
    return () => {
      live = false;
      window.clearTimeout(id);
    };
  }, [key]);
  return { next, wrong };
}
