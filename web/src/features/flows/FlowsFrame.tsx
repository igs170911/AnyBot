import type { ReactNode } from "react";
import { useT } from "../../i18n";
import { AutomationTabs } from "../../ui/AutomationTabs";
import { Page } from "../../ui/Page";

/**
 * The header of 自動化 › 工作流 when there is no canvas to show (a phone, or
 * no workflow yet): the same title and 日程｜工作流 tabs as the calendar.
 */
export function FlowsFrame({
  full,
  children,
}: {
  /** The whole window (the desktop's empty page); a list otherwise. */
  full?: boolean;
  children: ReactNode;
}) {
  const t = useT();
  return (
    <Page
      kind={full ? "full" : "list"}
      title={t("schedule.title")}
      tabs={<AutomationTabs value="flows" />}
    >
      {children}
    </Page>
  );
}
