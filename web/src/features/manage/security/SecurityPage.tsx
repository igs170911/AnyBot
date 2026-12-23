import { useCallback, useState } from "react";
import { useT } from "../../../i18n";
import { go } from "../../../lib/router";
import { type SecretList, secretsApi } from "../../../lib/secretsApi";
import { Page } from "../../../ui/Page";
import { Segmented } from "../../../ui/Segmented";
import { RulesPanel } from "../gate/RulesPanel";
import { BrowserCard } from "./BrowserCard";
import { PostsCard } from "./PostsCard";
import { RecoveryCard } from "./RecoveryCard";
import { SearchKeyCard } from "./SearchKeyCard";
import { SecretsCard } from "./SecretsCard";
import "./security.css";

type Tab = "secrets" | "rules" | "browser";
const TABS: Tab[] = ["secrets", "rules", "browser"];

/** The secrets, the web search key and the recovery key. */
function Secrets() {
  const [meta, setMeta] = useState<Pick<
    SecretList,
    "locked" | "recovery_acknowledged"
  > | null>(null);
  const onList = useCallback((l: SecretList) => setMeta(l), []);
  return (
    <>
      <SearchKeyCard />
      <SecretsCard onList={onList} />
      {meta && (
        <RecoveryCard
          key={`${meta.recovery_acknowledged}-${meta.locked}`}
          acknowledged={meta.recovery_acknowledged}
          locked={meta.locked}
          onChanged={() => secretsApi.list().then(setMeta)}
        />
      )}
    </>
  );
}

/** 管理 › 安全. `#/manage/security`, where web search sends people for its key, is the secrets; `/rules` the permission rules new Bots copy; `/browser` the browser and what was posted with it. */
export function SecurityPage({ sub }: { sub?: string }) {
  const t = useT();
  const tab = TABS.find((x) => x === sub) ?? "secrets";
  return (
    <Page
      kind="settings"
      title={t("manage.security")}
      tabs={
        <Segmented<Tab>
          label={t("security.pagesLabel")}
          value={tab}
          options={TABS.map((x) => ({
            value: x,
            label: t(`security.pages.${x}`),
          }))}
          onChange={(x) =>
            go(`#/manage/security${x === "secrets" ? "" : `/${x}`}`)
          }
        />
      }
    >
      {tab === "secrets" ? <Secrets /> : null}
      {tab === "rules" ? <RulesPanel bot={0} /> : null}
      {tab === "browser" ? (
        <>
          <BrowserCard />
          <PostsCard />
        </>
      ) : null}
    </Page>
  );
}
