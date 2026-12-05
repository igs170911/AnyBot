import { useState } from "react";
import { useT } from "../../../i18n";
import { Button } from "../../../ui/Button";
import { FieldRow } from "../../../ui/FieldRow";
import { Section } from "../../../ui/Section";
import { PasswordDialog } from "./PasswordDialog";

/** 「連線」: how devices reach AnyBot and the password they use (FR-set-17, 18). */
export function ConnectionCard() {
  const t = useT();
  const [changing, setChanging] = useState(false);
  return (
    <Section title={t("system.conn.title")}>
      <FieldRow label={t("system.conn.password")}>
        <Button onClick={() => setChanging(true)}>
          {t("system.conn.change")}
        </Button>
      </FieldRow>
      {changing && <PasswordDialog onClose={() => setChanging(false)} />}
    </Section>
  );
}
