import { useState } from "react";
import { t, useT } from "../../../i18n";
import { type Machine, machinesApi } from "../../../lib/machinesApi";
import { Dialog } from "../../../ui/Dialog";
import { saving } from "../../../ui/toastStore";

/** Removing a hand cuts its line and kills its key (FR-mach-9), so it asks first. */
export function RemoveMachineDialog({
  machine,
  onClose,
  onRemoved,
}: {
  machine: Machine;
  onClose: () => void;
  onRemoved: () => void;
}) {
  useT();
  const [busy, setBusy] = useState(false);
  async function remove() {
    setBusy(true);
    const done = await saving(async () => {
      await machinesApi.remove(machine.id);
      return true;
    });
    setBusy(false);
    if (done) onRemoved();
  }
  return (
    <Dialog
      title={t("machines.removeTitle", { name: machine.name })}
      onClose={onClose}
      confirm={{
        label: t("machines.remove"),
        variant: "danger",
        disabled: busy,
        onClick: () => void remove(),
      }}
    >
      <p>{t("machines.removeBody")}</p>
    </Dialog>
  );
}
