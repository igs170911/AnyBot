import { CalendarClock, Plus } from "lucide-react";
import { useT } from "../../i18n";
import { Button } from "../../ui/Button";
import { EmptyState } from "../../ui/EmptyState";
import { RowButton } from "../../ui/RowButton";
import type { Form } from "./formRule";
import { IDEAS, taskKey, titleKey } from "./scheduleIdeas";

/** Instead of an empty calendar while there is not one schedule: a few to start from, the form filled in. */
export function NoSchedules({ add }: { add: (start?: Partial<Form>) => void }) {
  const t = useT();
  return (
    <div className="sch-first">
      <EmptyState
        icon={CalendarClock}
        text={t("schedule.none")}
        action={
          <Button onClick={() => add()}>
            <Plus size={16} />
            {t("schedule.firstOne")}
          </Button>
        }
      />
      <div className="sch-ideas">
        {IDEAS.map(({ id, when }) => (
          <RowButton
            key={id}
            className="sch-idea"
            onClick={() => add({ ...when, task: t(taskKey(id)) })}
          >
            <b>{t(titleKey(id))}</b>
            <span>{t(taskKey(id))}</span>
          </RowButton>
        ))}
      </div>
    </div>
  );
}
