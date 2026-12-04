import { Hand } from "lucide-react";
import { useT } from "../../i18n";
import { Button } from "../../ui/Button";
import type { ScreenLine } from "./useScreenLine";

/** Next to the status line while the Bot is at a screen: 「我來操作」, or while the person drives 「交還給 Bot」. */
export function ScreenButtons({ line }: { line: ScreenLine }) {
  const t = useT();
  if (line.giveBack)
    return (
      <Button size="sm" variant="primary" onClick={line.giveBack}>
        {t("threads.live.giveBack")}
      </Button>
    );
  if (line.take)
    return (
      <Button size="sm" onClick={line.take}>
        <Hand size={16} aria-hidden="true" />
        {t("threads.live.takeOver")}
      </Button>
    );
  return null;
}
