import { useT } from "../../i18n";
import { Button } from "../../ui/Button";
import { StatusPill } from "../../ui/StatusPill";
import { saving } from "../../ui/toastStore";

/**
 * The foot of the drawer while the person drives: 「你在操作」 and 「交還給 Bot」 (taking over is the first thing
 * they do on the picture). In their own window (`own`, #550) closing that window is the hand-back: no button (the picture says so).
 */
export function Takeover(
  props: { take: (taken: boolean) => Promise<unknown> } | { own: true },
) {
  const t = useT();
  return (
    <>
      <StatusPill status="running">{t("threads.live.driving")}</StatusPill>
      {"own" in props ? null : (
        <Button
          variant="primary"
          onClick={() => void saving(() => props.take(false))}
        >
          {t("threads.live.giveBack")}
        </Button>
      )}
    </>
  );
}
