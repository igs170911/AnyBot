import type { ReactNode } from "react";
import { useT } from "../../i18n";
import { Button } from "../../ui/Button";
import { StatusPill } from "../../ui/StatusPill";
import { saving } from "../../ui/toastStore";

/** The foot of the drawer while the person drives: 「你在操作」 and 「交還給 Bot」 (taking over is the first thing they do on the picture). */
export function Takeover({
  take,
  more,
}: {
  take: (taken: boolean) => Promise<unknown>;
  /** Another button beside it. */
  more?: ReactNode;
}) {
  const t = useT();
  return (
    <>
      <StatusPill status="running">{t("threads.live.driving")}</StatusPill>
      <span className="live-acts">
        {more}
        <Button
          variant="primary"
          onClick={() => void saving(() => take(false))}
        >
          {t("threads.live.giveBack")}
        </Button>
      </span>
    </>
  );
}
