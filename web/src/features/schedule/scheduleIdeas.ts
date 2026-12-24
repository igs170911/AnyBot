/** Schedules to start from while there is none: what to do, and when. */
import type { Key } from "../../i18n";
import type { RuleForm } from "../../lib/scheduleRule";

export const IDEAS: { id: string; when: Partial<RuleForm> }[] = [
  { id: "news", when: { basic: "days", time: "08:00" } },
  { id: "todo", when: { adv: "workdays", time: "09:00" } },
  { id: "week", when: { basic: "weeks", days: ["fr"], time: "17:00" } },
];

export const titleKey = (id: string) => `schedule.idea.${id}Title` as Key;
export const taskKey = (id: string) => `schedule.idea.${id}` as Key;
