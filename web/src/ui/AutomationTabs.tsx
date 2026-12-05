import { useT } from "../i18n";
import { go } from "../lib/router";
import { Segmented } from "./Segmented";

export type AutomationTab = "schedule" | "flows";

const HREF: Record<AutomationTab, string> = {
  schedule: "#/schedule",
  flows: "#/automation",
};

/**
 * 「日程｜工作流」: the two tabs of 自動化 (wiki 19), the same on the calendar
 * and on the canvas so both read as one area.
 */
export function AutomationTabs({ value }: { value: AutomationTab }) {
  const t = useT();
  return (
    <Segmented<AutomationTab>
      label={t("schedule.tabsLabel")}
      value={value}
      onChange={(v) => v !== value && go(HREF[v])}
      options={[
        { value: "schedule", label: t("schedule.tabs.schedule") },
        { value: "flows", label: t("schedule.tabs.flows") },
      ]}
    />
  );
}
