import { FileUp, X } from "lucide-react";
import { useState } from "react";
import { t, useT } from "../../../i18n";
import { ApiError } from "../../../lib/api";
import { errorText } from "../../../lib/apiError";
import { type ImportRow, secretsApi } from "../../../lib/secretsApi";
import { Button } from "../../../ui/Button";
import { StatusPill } from "../../../ui/StatusPill";
import { saving } from "../../../ui/toastStore";

const PILL = { ok: "ok", exists: "untested", error: "error" } as const;

function statusText(r: ImportRow): string {
  if (r.status === "ok") return t("security.import.ok");
  if (r.status === "exists") return t("security.import.exists");
  return t("security.import.error", { why: errorText(400, { code: r.code }) });
}

/** FR-sec-21: pick a CSV from a password manager or browser, see each line's state, then import. */
export function ImportDialog({
  onClose,
  onImported,
}: {
  onClose: () => void;
  onImported: () => void;
}) {
  useT();
  const [csv, setCsv] = useState("");
  const [rows, setRows] = useState<ImportRow[] | null>(null);
  const [error, setError] = useState("");

  async function pick(file: File | undefined) {
    if (!file) return;
    setError("");
    const text = await file.text();
    try {
      const r = await secretsApi.importCsv(text, false);
      setCsv(text);
      setRows(r.rows);
    } catch (e) {
      setRows(null);
      setError(e instanceof ApiError ? e.message : t("security.import.failed"));
    }
  }

  async function run() {
    const done = await saving(() => secretsApi.importCsv(csv, true));
    if (done) onImported();
  }

  const ready = rows?.filter((r) => r.status === "ok").length ?? 0;
  return (
    <div className="overlay">
      <div
        className="dialog secret-dialog secret-import"
        role="dialog"
        aria-label={t("security.import.title")}
      >
        <h2>
          <FileUp size={18} />
          {t("security.import.title")}
          <button
            type="button"
            className="icon-btn dialog-x"
            aria-label={t("security.dialog.close")}
            onClick={onClose}
          >
            <X size={18} />
          </button>
        </h2>
        <p className="sub">{t("security.import.blurb")}</p>
        <input
          type="file"
          accept=".csv,text/csv"
          aria-label={t("security.import.file")}
          onChange={(e) => pick(e.target.files?.[0])}
        />
        {error && (
          <p className="error" role="alert">
            {error}
          </p>
        )}
        {rows && (
          <ul className="import-rows">
            {rows.map((r) => (
              <li key={r.line}>
                <b>{r.name}</b>
                <span className="sub">
                  {[r.username, r.site]
                    .filter(Boolean)
                    .join(t("security.join"))}
                </span>
                <StatusPill status={PILL[r.status]}>{statusText(r)}</StatusPill>
              </li>
            ))}
          </ul>
        )}
        <div className="actions">
          <Button onClick={onClose}>{t("security.dialog.cancel")}</Button>
          <Button variant="primary" disabled={ready === 0} onClick={run}>
            {t("security.import.run", { n: ready })}
          </Button>
        </div>
      </div>
    </div>
  );
}
