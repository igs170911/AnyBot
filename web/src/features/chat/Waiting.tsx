import { useEffect, useState } from "react";
import { t, useT } from "../../i18n";

/** Seconds before the wait is said in words, and before it is called a long one. */
const SAY_AFTER = 8;
const LONG_AFTER = 45;

/** How the wait since `at` reads after `now`: nothing at first, then for how long, then that one can go. */
export function waitWords(at: number, now: number): string {
  const s = Math.floor((now - at) / 1000);
  if (s < SAY_AFTER) return "";
  const time =
    s < 60
      ? t("chat.wait.seconds", { n: s })
      : t("chat.wait.minutes", { n: Math.floor(s / 60) });
  return s < LONG_AFTER
    ? t("chat.wait.still", { time })
    : t("chat.wait.long", { time });
}

/**
 * Where the answer will be, before its first word: three dots, so a sent message never looks like
 * nothing happened. The line over the box says the same to a screen reader.
 */
export function Waiting({ since }: { since: number }) {
  useT();
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    const id = window.setInterval(() => setNow(Date.now()), 1000);
    return () => window.clearInterval(id);
  }, []);
  const words = waitWords(since, now);
  return (
    <p className="reply-wait" aria-hidden="true">
      <span className="reply-dots">
        <i />
        <i />
        <i />
      </span>
      {words}
    </p>
  );
}
