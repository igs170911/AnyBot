import { useEffect } from "react";
import { needsYou, useNow } from "../../lib/nowStore";
import { replace } from "../../lib/router";

/**
 * Where AnyBot opens (user, 12-23): on 「現在」 when something needs the person, else where it always
 * did (the last Bot, or the Bot list on a phone). Decided once each time AnyBot opens, and never
 * after the person has gone somewhere.
 */
export function useLanding(opts: {
  want: boolean;
  /** No page and no Bot is chosen. */
  atHome: boolean;
  landed: () => void;
}) {
  const { want, atHome, landed } = opts;
  const { now, failed } = useNow();
  useEffect(() => {
    if (!want) return;
    if (atHome && !now && !failed) return;
    if (atHome && now && needsYou(now)) replace("#/now");
    landed();
  }, [want, atHome, now, failed, landed]);
}
