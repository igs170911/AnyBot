import {
  CalendarClock,
  CirclePlay,
  type LucideIcon,
  Webhook,
} from "lucide-react";
import { t } from "../../i18n";
import type { NodeKind } from "../../lib/api/flows";

/** What starts a workflow (wiki 18 FR-wf-4). */
export type TriggerOn = NonNullable<
  Extract<NodeKind, { type: "trigger" }>["on"]
>;

/** The kinds of start the trigger group of 「＋ 新增節點」 lists. */
export const TRIGGERS: TriggerOn[] = ["manual", "schedule", "webhook"];

export const TRIGGER_ICON: Record<TriggerOn, LucideIcon> = {
  manual: CirclePlay,
  schedule: CalendarClock,
  webhook: Webhook,
};

const NAME = {
  manual: "flows.manual",
  schedule: "flows.scheduled",
  webhook: "flows.webhook",
} as const;

const SUB = {
  manual: "flows.manualSub",
  schedule: "flows.scheduledSub",
  webhook: "flows.webhookSub",
} as const;

/** A kind of start's name: 手動, 定時, Webhook. */
export const triggerName = (on: TriggerOn = "manual") => t(NAME[on]);

/** The line under it on the card. */
export const triggerSub = (on: TriggerOn = "manual") => t(SUB[on]);
