import { Fragment, useState } from "react";
import { useT } from "../../../i18n";
import { api } from "../../../lib/api";
import { ChangeHistory } from "../../../ui/ChangeHistory";
import { Page } from "../../../ui/Page";
import { BackupCard } from "./BackupCard";
import { ConnectionRows } from "./ConnectionRows";
import { Diagnostics } from "./Diagnostics";
import { FilesCard } from "./FilesCard";
import { HttpsCard } from "./HttpsCard";
import { LanguageCard } from "./LanguageCard";
import { NeedsCard } from "./NeedsCard";
import { SandboxCard } from "./SandboxCard";
import { StorageCard } from "./StorageCard";
import { ThemeCard } from "./ThemeCard";
import { UpdateCard } from "./UpdateCard";

export function SystemPage() {
  // putting a change back makes the cards read their values again
  const [rev, setRev] = useState(0);
  const t = useT();
  return (
    <Page kind="settings" title={t("manage.system")}>
      <Fragment key={rev}>
        <ThemeCard />
        <LanguageCard />
        <BackupCard />
        <UpdateCard />
        <HttpsCard>
          <ConnectionRows />
        </HttpsCard>
        <SandboxCard />
        <StorageCard />
        <FilesCard />
      </Fragment>
      <NeedsCard />
      <Diagnostics />
      <ChangeHistory
        load={api.systemHistory}
        reverted={() => setRev((n) => n + 1)}
      />
    </Page>
  );
}
