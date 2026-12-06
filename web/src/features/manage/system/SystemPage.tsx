import { Fragment, useState } from "react";
import { useT } from "../../../i18n";
import { api } from "../../../lib/api";
import { useUpdateAvailable } from "../../../lib/updateDot";
import { ChangeHistory } from "../../../ui/ChangeHistory";
import { Disclosure } from "../../../ui/Disclosure";
import { Dot } from "../../../ui/Dot";
import { Page } from "../../../ui/Page";
import { NotifyCard } from "../../notify/NotifyCard";
import { BackupCard } from "./BackupCard";
import { ConnectionRows } from "./ConnectionRows";
import { Diagnostics } from "./Diagnostics";
import { FilesCard } from "./FilesCard";
import { HttpsCard } from "./HttpsCard";
import { NeedsCard } from "./NeedsCard";
import { SandboxCard } from "./SandboxCard";
import { StorageCard } from "./StorageCard";
import { ThemeCard } from "./ThemeCard";
import { UpdateCard } from "./UpdateCard";
import "./connection.css";

/** `#/manage/system/<sub>` opens the group holding that card (a link to https); a new `sub` while open does too (the keys). */
const MORE = ["more", "https", "update"];

/**
 * 管理 › 系統 (FR-set-UX, ui-v6-system.png): only 外觀, 通知 and 備份 show;
 * 「連線、更新、診斷」 and 「這台電腦和資料」 are folded away, the first with
 * the update dot while a new version waits.
 */
export function SystemPage({ sub }: { sub?: string }) {
  // putting a change back makes the cards read their values again
  const [rev, setRev] = useState(0);
  const t = useT();
  const update = useUpdateAvailable();
  return (
    <Page kind="settings" title={t("manage.system")}>
      <Fragment key={rev}>
        <ThemeCard />
        <NotifyCard />
        <BackupCard />
      </Fragment>
      <div className="sys-group">
        <Disclosure
          key={`more-${sub ?? ""}`}
          title={t("system.group.more")}
          mark={update ? <Dot label={t("update.dot")} /> : undefined}
          defaultOpen={MORE.includes(sub ?? "")}
        >
          <Fragment key={rev}>
            <HttpsCard>
              <ConnectionRows />
            </HttpsCard>
            <UpdateCard />
          </Fragment>
          <Diagnostics />
          <ChangeHistory
            load={api.systemHistory}
            reverted={() => setRev((n) => n + 1)}
          />
        </Disclosure>
      </div>
      <div className="sys-group">
        <Disclosure
          key={`machine-${sub ?? ""}`}
          title={t("system.group.machine")}
          defaultOpen={sub === "machine"}
        >
          <NeedsCard />
          <Fragment key={rev}>
            <SandboxCard />
            <StorageCard />
            <FilesCard />
          </Fragment>
        </Disclosure>
      </div>
    </Page>
  );
}
