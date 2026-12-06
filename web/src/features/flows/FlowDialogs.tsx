import { useState } from "react";
import { useT } from "../../i18n";
import { isEnter } from "../../lib/ime";
import { Dialog } from "../../ui/Dialog";
import { FieldRow } from "../../ui/FieldRow";
import { TextField } from "../../ui/TextField";

/** 「重新命名工作流」: one line, the old name filled in. */
export function RenameDialog({
  name,
  close,
  save,
}: {
  name: string;
  close: () => void;
  save: (name: string) => void;
}) {
  const t = useT();
  const [v, setV] = useState(name);
  const ok = v.trim() !== "" && v.trim().length <= 60;
  return (
    <Dialog
      title={t("flows.renameTitle")}
      onClose={close}
      confirm={{
        label: t("common.save"),
        disabled: !ok,
        onClick: () => save(v.trim()),
      }}
    >
      <FieldRow label={t("flows.name")} stacked>
        <TextField
          aria-label={t("flows.name")}
          value={v}
          maxLength={60}
          autoFocus
          onChange={(e) => setV(e.target.value)}
          onKeyDown={(e) => {
            if (isEnter(e) && ok) save(v.trim());
          }}
        />
      </FieldRow>
    </Dialog>
  );
}

/** 「刪除「晨報」？」 with what goes and what stays. */
export function DeleteDialog({
  name,
  close,
  confirm,
}: {
  name: string;
  close: () => void;
  confirm: () => void;
}) {
  const t = useT();
  return (
    <Dialog
      title={t("flows.deleteAsk", { name })}
      onClose={close}
      confirm={{
        label: t("flows.remove"),
        variant: "danger",
        onClick: confirm,
      }}
    >
      <p className="sub">{t("flows.deleteBody")}</p>
    </Dialog>
  );
}
