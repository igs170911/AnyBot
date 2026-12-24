import { useT } from "../../i18n";
import type { Bot } from "../../lib/api";
import { go } from "../../lib/router";
import { Page } from "../../ui/Page";
import { Segmented } from "../../ui/Segmented";
import { TaskList } from "./TaskList";
import { UsageTab } from "./UsageTab";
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
      title={t(tab === "usage" ? "tasks.tabs.usage" : "tasks.title")}
      tabs={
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
      {tab === "tasks" ? <TaskList bots={bots} /> : <UsageTab bots={bots} />}
    </Page>
  );
}
