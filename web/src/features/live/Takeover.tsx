import { Hand } from "lucide-react";
import { useT } from "../../i18n";
import { Button } from "../../ui/Button";
import { StatusPill } from "../../ui/StatusPill";
import { saving } from "../../ui/toastStore";

/** The foot of the drawer: 「我來操作」, or while the person drives 「你在操作」 and 「交還給 Bot」. */
export function Takeover({
  taken,
  take,
}: {
  taken: boolean;
  take: (taken: boolean) => Promise<unknown>;
}) {
  const t = useT();
  return taken ? (
    <>
      <StatusPill status="running">{t("threads.live.driving")}</StatusPill>
      <Button variant="primary" onClick={() => void saving(() => take(false))}>
        {t("threads.live.giveBack")}
      </Button>
    </>
  ) : (
    <Button onClick={() => void saving(() => take(true))}>
      <Hand size={16} aria-hidden="true" />
      {t("threads.live.takeOver")}
    </Button>
  );
}
