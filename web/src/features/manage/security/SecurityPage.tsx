import { useCallback, useState } from "react";
import { useT } from "../../../i18n";
import { type SecretList, secretsApi } from "../../../lib/secretsApi";
import { Page } from "../../../ui/Page";
import { RulesPanel } from "../gate/RulesPanel";
import { BrowserCard } from "./BrowserCard";
import { PostsCard } from "./PostsCard";
import { RecoveryCard } from "./RecoveryCard";
import { SearchKeyCard } from "./SearchKeyCard";
import { SecretsCard } from "./SecretsCard";
import "./security.css";

/** 管理 › 安全 (`#/manage/security`, where web search sends people for its key): web search, the secrets, the recovery key, the permission rules and the browser. */
export function SecurityPage() {
  const [meta, setMeta] = useState<Pick<
    SecretList,
    "locked" | "recovery_acknowledged"
  > | null>(null);
  const onList = useCallback((l: SecretList) => setMeta(l), []);
  const t = useT();
  return (
    <Page kind="settings" title={t("manage.security")}>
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
      <RulesPanel bot={0} />
      <BrowserCard />
      <PostsCard />
    </Page>
  );
}
