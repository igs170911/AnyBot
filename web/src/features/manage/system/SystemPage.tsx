import { Fragment, useState } from "react";
import { useT } from "../../../i18n";
import { api } from "../../../lib/api";
import { ChangeHistory } from "../../../ui/ChangeHistory";
import { Disclosure } from "../../../ui/Disclosure";
import { Page } from "../../../ui/Page";
import { ConnectionCard } from "./ConnectionCard";
import { Diagnostics } from "./Diagnostics";
import { FilesCard } from "./FilesCard";
import { HttpsCard } from "./HttpsCard";
import { LanguageCard } from "./LanguageCard";
import { SandboxCard } from "./SandboxCard";
import { StorageCard } from "./StorageCard";
import { ThemeCard } from "./ThemeCard";

export function SystemPage() {
  // putting a change back makes the cards read their values again
  const [rev, setRev] = useState(0);
  const t = useT();
  return (
    <Page kind="settings" title={t("manage.system")}>
      <Fragment key={rev}>
        <ThemeCard />
        <LanguageCard />
        <HttpsCard />
        <SandboxCard />
        <StorageCard />
        <FilesCard />
      </Fragment>
      <Disclosure title={t("system.more")}>
        <ConnectionCard />
        <Diagnostics />
      </Disclosure>
      <ChangeHistory
        load={api.systemHistory}
        reverted={() => setRev((n) => n + 1)}
      />
    </Page>
  );
}
