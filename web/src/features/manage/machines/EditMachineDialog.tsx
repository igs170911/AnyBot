import { useState } from "react";
import { t, useT } from "../../../i18n";
import { type Machine, machinesApi } from "../../../lib/machinesApi";
import { Dialog } from "../../../ui/Dialog";
import { FieldRow } from "../../../ui/FieldRow";
import { TextField } from "../../../ui/TextField";
import { saving } from "../../../ui/toastStore";

/** 改名和別名 (FR-mach-3, FR-mach-12): the alias is what the person can say in the chat. */
export function EditMachineDialog({
  machine,
  onClose,
  onSaved,
}: {
  machine: Machine;
  onClose: () => void;
  onSaved: () => void;
}) {
  useT();
  const [name, setName] = useState(machine.name);
  const [alias, setAlias] = useState(machine.alias);
  const [busy, setBusy] = useState(false);

  async function save() {
    setBusy(true);
    const done = await saving(
      () => machinesApi.edit(machine.id, { name, alias }),
      t("machines.title"),
    );
    setBusy(false);
    if (done) onSaved();
  }

  return (
    <Dialog
      title={t("machines.editTitle")}
      onClose={onClose}
      confirm={{
        label: t("machines.save"),
        disabled: busy || name.trim() === "",
        onClick: () => void save(),
      }}
    >
      <FieldRow label={t("machines.name")} stacked>
        <TextField
          value={name}
          onChange={(e) => setName(e.target.value)}
          aria-label={t("machines.name")}
        />
      </FieldRow>
      <FieldRow label={t("machines.alias")} stacked>
        <TextField
          value={alias}
          onChange={(e) => setAlias(e.target.value)}
          aria-label={t("machines.alias")}
        />
      </FieldRow>
    </Dialog>
  );
}
