import { Volume2 } from "lucide-react";
import { useState } from "react";
import { createPortal } from "react-dom";
import { useT } from "../../../i18n";
import { playChime, primeChime } from "../../../lib/chime";
import { stateLabel } from "../../../lib/notifyCore";
import { setTabAlert, useTabAlert } from "../../../lib/tabAlert";
import { useNotify } from "../../../lib/useNotify";
import { Button } from "../../../ui/Button";
import { FieldRow } from "../../../ui/FieldRow";
import { NotifyDialog } from "../../../ui/NotifyDialog";
import { Section } from "../../../ui/Section";
import { Toggle } from "../../../ui/Toggle";

/**
 * 「通知」 on 管理 › 系統 (FR-set-15, 16): the one switch for this tab's sound
 * and title count (with 試聽), and whether this device shows system
 * notifications, 「設定」 opening the same dialog as the 「你」 menu.
 */
export function NotifyCard() {
  const t = useT();
  const notify = useNotify();
  const tab = useTabAlert();
  const [open, setOpen] = useState(false);
  return (
    <Section title={t("notify.title")}>
      <FieldRow label={t("notify.card.sound")}>
        <Button
          variant="ghost"
          size="sm"
          aria-label={t("notify.previewAria")}
          onClick={() => {
            primeChime();
            playChime();
          }}
        >
          <Volume2 size={16} aria-hidden="true" />
          {t("notify.preview")}
        </Button>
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
