import { Trash2 } from "lucide-react";
import { useState } from "react";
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
      <div className="dialog" role="alertdialog" aria-label="刪除秘密">
        <h2>
          <Trash2 size={18} />
          刪除「{secret.name}」？
        </h2>
        <p>刪掉以後無法復原；用到它的指令會失敗，要重新加才能再用。</p>
        <div className="actions">
          <Button onClick={onClose}>取消</Button>
          <Button variant="danger" disabled={busy} onClick={remove}>
            刪除
          </Button>
        </div>
      </div>
    </div>
  );
}
