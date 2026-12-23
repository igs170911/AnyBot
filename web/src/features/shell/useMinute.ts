import { useEffect, useState } from "react";

const MINUTE_MS = 60_000;

/** Draws again every minute, so 「3 分鐘」 does not stand still while nothing happens. */
export function useMinute() {
  const [, tick] = useState(0);
  useEffect(() => {
    const id = window.setInterval(() => tick((n) => n + 1), MINUTE_MS);
    return () => window.clearInterval(id);
  }, []);
}
