import { useCallback, useState } from "react";
import { useT } from "../../../i18n";
import { type SecretList, secretsApi } from "../../../lib/secretsApi";
import { Page } from "../../../ui/Page";
import { RulesPanel } from "../gate/RulesPanel";
import { RecoveryCard } from "./RecoveryCard";
import { SecretsCard } from "./SecretsCard";
import "./security.css";

/** 管理 › 安全: the secrets and the recovery key. */
export function SecurityPage() {
  const [meta, setMeta] = useState<Pick<
    SecretList,
    "locked" | "recovery_acknowledged"
  > | null>(null);
  const onList = useCallback((l: SecretList) => setMeta(l), []);
  const t = useT();
  return (
    <Page kind="settings" title={t("manage.security")}>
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
    </Page>
  );
}
