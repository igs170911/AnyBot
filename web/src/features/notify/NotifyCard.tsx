import { useState } from "react";
import { createPortal } from "react-dom";
import { useT } from "../../i18n";
import { stateLabel } from "../../lib/notifyCore";
import { setTabAlert, useTabAlert } from "../../lib/tabAlert";
import { Button } from "../../ui/Button";
import { FieldRow } from "../../ui/FieldRow";
import { Section } from "../../ui/Section";
import { Toggle } from "../../ui/Toggle";
import { NotifyDialog } from "./NotifyDialog";
import { useNotify } from "./useNotify";

/**
 * 「通知」 on 管理 › 系統 (FR-set-15): the sound of this tab, and whether this
 * device shows system notifications, with 「設定」 opening the same dialog as
 * the 「你」 menu (one set of controls, two ways in).
 */
export function NotifyCard() {
  const t = useT();
  const notify = useNotify();
  const tab = useTabAlert();
  const [open, setOpen] = useState(false);
  return (
    <Section title={t("notify.title")}>
      <FieldRow label={t("notify.card.sound")}>
        <Toggle
          label={t("notify.card.sound")}
          on={tab}
          onChange={setTabAlert}
        />
      </FieldRow>
      <FieldRow label={t("notify.card.push")}>
        <span className="sub">{stateLabel(notify.state)}</span>
        <Button size="sm" onClick={() => setOpen(true)}>
          {t("notify.card.open")}
        </Button>
      </FieldRow>
      {open
        ? createPortal(
            <NotifyDialog notify={notify} close={() => setOpen(false)} />,
            document.body,
          )
        : null}
    </Section>
  );
}
