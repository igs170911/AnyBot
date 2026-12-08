import { useState } from "react";
import { useT } from "../../i18n";
import { ApiError, api, type Group } from "../../lib/api";
import { Button } from "../../ui/Button";
import { Dialog } from "../../ui/Dialog";
import { TextField } from "../../ui/TextField";

/** Asks for a name and makes a new section with it. */
export function GroupNameDialog({
  close,
  made,
}: {
  close: () => void;
  made: (g: Group) => void;
}) {
  const t = useT();
  const [name, setName] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const submit = async () => {
    setBusy(true);
    setError("");
    try {
      made(await api.createGroup(name));
    } catch (e) {
      setError(e instanceof ApiError ? e.message : t("shell.createFailed"));
      setBusy(false);
    }
  };
  return (
    <Dialog
      title={t("shell.groupNew.label")}
      onClose={close}
      footer={
        <>
          <Button onClick={close}>{t("shell.group.cancel")}</Button>
          <Button
            variant="primary"
            disabled={busy || name.trim() === ""}
            onClick={() => void submit()}
          >
            {t("shell.groupNew.create")}
          </Button>
        </>
      }
    >
      <form
        onSubmit={(e) => {
          e.preventDefault();
          if (!busy && name.trim() !== "") void submit();
        }}
      >
        <TextField
          aria-label={t("shell.group.name")}
          placeholder={t("shell.groupNew.placeholder")}
          value={name}
          maxLength={20}
          ref={(el) => el?.focus()}
          onChange={(e) => setName(e.target.value)}
        />
      </form>
      {error ? <p className="error">{error}</p> : null}
    </Dialog>
  );
}
