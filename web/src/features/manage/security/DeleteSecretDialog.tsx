import { Trash2 } from "lucide-react";
import { useState } from "react";
import { t, useT } from "../../../i18n";
import { type Secret, secretsApi } from "../../../lib/secretsApi";
import { Button } from "../../../ui/Button";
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
    <div className="overlay">
      <div
        className="dialog"
        role="alertdialog"
        aria-label={t("security.del.label")}
      >
        <h2>
          <Trash2 size={18} />
          {t("security.del.title", { name: secret.name })}
        </h2>
        <p>{t("security.del.body")}</p>
        <div className="actions">
          <Button onClick={onClose}>{t("security.del.cancel")}</Button>
          <Button variant="danger" disabled={busy} onClick={remove}>
            {t("security.del.delete")}
          </Button>
        </div>
      </div>
    </div>
  );
}
