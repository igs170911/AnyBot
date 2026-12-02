import { useState } from "react";
import { useT } from "../../i18n";
import type { Bot } from "../../lib/api";
import { Page } from "../../ui/Page";
import { Segmented } from "../../ui/Segmented";
import { FileList } from "./FileList";
import { WorkDirBrowser } from "./WorkDirBrowser";
import "./files.css";

type Tab = "files" | "work";

/** The 檔案 page: every file in and out, and a way to browse the work folders. */
export function FilesPage({ bots }: { bots: Bot[] }) {
  const t = useT();
  const [tab, setTab] = useState<Tab>("files");
  return (
    <Page
      title={t("outputs.title")}
      actions={
        <Segmented<Tab>
          label={t("outputs.tabsLabel")}
          value={tab}
          onChange={setTab}
          options={[
            { value: "files", label: t("outputs.tabs.files") },
            { value: "work", label: t("outputs.tabs.work") },
          ]}
        />
      }
    >
      {tab === "files" ? (
        <FileList bots={bots} />
      ) : (
        <WorkDirBrowser bots={bots} />
      )}
    </Page>
  );
}
