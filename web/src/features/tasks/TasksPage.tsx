import { useT } from "../../i18n";
import type { Bot } from "../../lib/api";
import { go } from "../../lib/router";
import { Page } from "../../ui/Page";
import { Segmented } from "../../ui/Segmented";
import { TaskList } from "./TaskList";
import { UsagePage } from "./UsagePage";
import "./tasks.css";

/** The 任務 page (every Bot's tasks) and its 用量 tab. */
export function TasksPage({
  bots,
  tab,
}: {
  bots: Bot[];
  tab: "tasks" | "usage";
}) {
  const t = useT();
  return (
    <Page
      title={t("tasks.title")}
      actions={
        <Segmented<"tasks" | "usage">
          label={t("tasks.tabsLabel")}
          value={tab}
          onChange={(v) => go(v === "usage" ? "#/usage" : "#/activity")}
          options={[
            { value: "tasks", label: t("tasks.tabs.list") },
            { value: "usage", label: t("tasks.tabs.usage") },
          ]}
        />
      }
    >
      {tab === "tasks" ? <TaskList bots={bots} /> : <UsagePage bots={bots} />}
    </Page>
  );
}
