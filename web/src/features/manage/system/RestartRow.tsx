import { useState } from "react";
import { useT } from "../../../i18n";
import { ApiError } from "../../../lib/api";
import { Button } from "../../../ui/Button";
import { Dialog } from "../../../ui/Dialog";
import { FieldRow } from "../../../ui/FieldRow";
import { restartAndReturn } from "./restart";

/** 「重新啟動」: asks first, then waits for AnyBot to come back (FR-set-18, 28). */
export function RestartRow() {
  const t = useT();
  const [asking, setAsking] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  async function go() {
    setAsking(false);
    setBusy(true);
    setError("");
    try {
      await restartAndReturn(
        (url) => window.location.assign(url),
        () => window.location.reload(),
      );
    } catch (e) {
      setBusy(false);
      setError(e instanceof ApiError ? e.message : t("system.restart.failed"));
    }
  }

  return (
    <FieldRow label={t("system.restart.label")}>
      <Button onClick={() => setAsking(true)} disabled={busy}>
        {busy ? t("system.restart.busy") : t("system.restart.label")}
      </Button>
      {error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
      {asking && (
        <Dialog
          title={t("system.restart.title")}
          onClose={() => setAsking(false)}
          confirm={{
            label: t("system.restart.label"),
            onClick: () => void go(),
          }}
        >
          <p>{t("system.restart.body")}</p>
        </Dialog>
      )}
    </FieldRow>
  );
}
