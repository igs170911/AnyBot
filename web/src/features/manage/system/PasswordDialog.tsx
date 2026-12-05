import { useState } from "react";
import { useT } from "../../../i18n";
import { ApiError, api } from "../../../lib/api";
import { Dialog } from "../../../ui/Dialog";
import { FieldRow } from "../../../ui/FieldRow";
import { TextField } from "../../../ui/TextField";
import { toast } from "../../../ui/toastStore";

/** 「改密碼」: the old password, then the new one; the other devices sign in again (FR-set-17). */
export function PasswordDialog({ onClose }: { onClose: () => void }) {
  const t = useT();
  const [old, setOld] = useState("");
  const [next, setNext] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);

  async function change() {
    setBusy(true);
    setError("");
    try {
      const r = await api.changePassword(old, next);
      toast.saved(t("system.conn.changed", { n: r.devices_logged_out }));
      onClose();
    } catch (e) {
      setError(e instanceof ApiError ? e.message : t("system.conn.failed"));
      setBusy(false);
    }
  }

  return (
    <Dialog
      title={t("system.conn.changeTitle")}
      onClose={onClose}
      confirm={{
        label: t("system.conn.change"),
        onClick: () => void change(),
        disabled: busy || !old || !next,
      }}
    >
      <FieldRow label={t("system.conn.old")} stacked>
        <TextField
          type="password"
          autoComplete="current-password"
          aria-label={t("system.conn.old")}
          value={old}
          onChange={(e) => setOld(e.target.value)}
        />
      </FieldRow>
      <FieldRow label={t("system.conn.new")} stacked>
        <TextField
          type="password"
          autoComplete="new-password"
          aria-label={t("system.conn.new")}
          value={next}
          error={error || undefined}
          onChange={(e) => setNext(e.target.value)}
        />
      </FieldRow>
    </Dialog>
  );
}
