import { useState } from "react";
import { useT } from "../../i18n";
import { ApiError, api, type Group } from "../../lib/api";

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
    <div className="overlay">
      <form
        className="dialog"
        role="dialog"
        aria-label={t("shell.groupNew.label")}
        onSubmit={(e) => {
          e.preventDefault();
          void submit();
        }}
      >
        <h2>{t("shell.groupNew.label")}</h2>
        <input
          className="dialog-input"
          aria-label={t("shell.group.name")}
          placeholder={t("shell.groupNew.placeholder")}
          value={name}
          maxLength={20}
          ref={(el) => el?.focus()}
          onChange={(e) => setName(e.target.value)}
        />
        {error ? <p className="error">{error}</p> : null}
        <div className="actions">
          <button type="button" className="btn" onClick={close}>
            {t("shell.group.cancel")}
          </button>
          <button
            type="submit"
            className="btn primary"
            disabled={busy || name.trim() === ""}
          >
            {t("shell.groupNew.create")}
          </button>
        </div>
      </form>
    </div>
  );
}
