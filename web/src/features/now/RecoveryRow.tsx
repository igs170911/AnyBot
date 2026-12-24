import { ChevronRight, KeyRound } from "lucide-react";
import { useEffect, useState } from "react";
import { useT } from "../../i18n";
import { secretsApi } from "../../lib/secretsApi";
import { ListRow } from "../../ui/ListRow";
import { Section } from "../../ui/Section";

/** One line while the recovery key was put off (「稍後再抄」): without it the secrets are lost with this computer. */
export function RecoveryRow() {
  const t = useT();
  const [open, setOpen] = useState(false);
  useEffect(() => {
    secretsApi
      .list()
      .then((r) => setOpen(!r.locked && !r.recovery_acknowledged))
      .catch(() => {});
  }, []);
  if (!open) return null;
  return (
    <Section look="list" title={t("now.todo")}>
      <ListRow
        icon={KeyRound}
        title={t("now.recovery")}
        meta={[t("now.recoveryWhy")]}
        href="#/manage/security"
        status={<ChevronRight size={16} aria-hidden="true" />}
      />
    </Section>
  );
}
