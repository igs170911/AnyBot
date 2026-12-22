import { CalendarClock, Plus } from "lucide-react";
import { useT } from "../../i18n";
import { Button } from "../../ui/Button";
import { EmptyState } from "../../ui/EmptyState";

/** Instead of an empty calendar while there is not one schedule. */
export function NoSchedules({ add }: { add: () => void }) {
  const t = useT();
  return (
    <EmptyState
      icon={CalendarClock}
      text={t("schedule.none")}
      action={
        <Button onClick={add}>
          <Plus size={16} />
          {t("schedule.firstOne")}
        </Button>
      }
    />
  );
}
