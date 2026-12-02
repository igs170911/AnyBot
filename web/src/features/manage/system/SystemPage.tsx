import { Fragment, useState } from "react";
import { api } from "../../../lib/api";
import { ChangeHistory } from "../../../ui/ChangeHistory";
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
  return (
    <>
      <Fragment key={rev}>
        <ThemeCard />
        <LanguageCard />
        <HttpsCard />
        <SandboxCard />
        <StorageCard />
        <FilesCard />
      </Fragment>
      <Diagnostics />
      <ChangeHistory
        load={api.systemHistory}
        reverted={() => setRev((n) => n + 1)}
      />
    </>
  );
}
