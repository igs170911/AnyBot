import { useState } from "react";
import { t, useT } from "../../../i18n";
import { type Secret, secretsApi } from "../../../lib/secretsApi";
import { Dialog } from "../../../ui/Dialog";
import { saving } from "../../../ui/toastStore";

/** Deleting cannot be undone, so it asks first. */
export function DeleteSecretDialog({
  secret,
  onClose,
  onDeleted,
}: {
  secret: Secret;
  onClose: () => void;
  onDeleted: () => void;
}) {
  useT();
  const [busy, setBusy] = useState(false);
  async function remove() {
    setBusy(true);
    const done = await saving(async () => {
      await secretsApi.remove(secret.id);
      return true;
    });
    setBusy(false);
    if (done) onDeleted();
  }
  return (
    <Dialog
      title={t("security.del.title", { name: secret.name })}
      label={t("security.del.label")}
      onClose={onClose}
      confirm={{
        label: t("security.del.delete"),
        variant: "danger",
        disabled: busy,
        onClick: () => void remove(),
      }}
    >
      <p>{t("security.del.body")}</p>
    </Dialog>
  );
}
