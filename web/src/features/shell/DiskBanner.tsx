import { HardDrive } from "lucide-react";
import { useEffect, useState } from "react";
import { useT } from "../../i18n";
import { api } from "../../lib/api";

/** How often to ask the server whether the disk is still full. */
export const DISK_POLL_MS = 10_000;

/**
 * The red bar across the top while the server cannot write (the disk is full):
 * the Bots are paused, and it goes by itself once writes work again.
 */
export function DiskBanner() {
  const t = useT();
  const [full, setFull] = useState(false);
  useEffect(() => {
    let live = true;
    const ask = () =>
      api
        .disk()
        .then((r) => live && setFull(r.full))
        .catch(() => {});
    ask();
    const timer = window.setInterval(ask, DISK_POLL_MS);
    return () => {
      live = false;
      window.clearInterval(timer);
    };
  }, []);
  if (!full) return null;
  return (
    <div className="disk-full" role="alert">
      <HardDrive size={15} aria-hidden="true" />
      <span>{t("shell.diskFull")}</span>
    </div>
  );
}
