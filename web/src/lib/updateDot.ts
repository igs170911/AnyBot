import { useEffect, useState } from "react";
import { api } from "./api";
import { onServerEvent } from "./eventStream";

/**
 * Whether a newer version is there (FR-set-26): the yellow dot by 「管理」.
 * Read once, and again whenever a check or an update is written down in any tab.
 */
export function useUpdateAvailable(): boolean {
  const [available, setAvailable] = useState(false);
  useEffect(() => {
    let live = true;
    const load = () =>
      api
        .updateStatus()
        .then((s) => live && setAvailable(s.available))
        .catch(() => undefined);
    load();
    const off = onServerEvent((e) => {
      if (e.kind.startsWith("update.")) load();
    });
    return () => {
      live = false;
      off();
    };
  }, []);
  return available;
}
