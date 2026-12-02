import { useState } from "react";
import { useT } from "../../../i18n";
import { ApiError, api, type HttpsStatus } from "../../../lib/api";
import { Button } from "../../../ui/Button";

/** Upload a certificate chain and its key; used instead of AnyBot's own. */
export function CustomCertForm({
  onDone,
  onCancel,
}: {
  onDone: (s: HttpsStatus) => void;
  onCancel: () => void;
}) {
  const t = useT();
  const [cert, setCert] = useState<File | null>(null);
  const [key, setKey] = useState<File | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  async function send() {
    if (!cert || !key) return;
    setBusy(true);
    setError("");
    try {
      onDone(await api.uploadCert(await cert.text(), await key.text()));
    } catch (e) {
      setError(
        e instanceof ApiError ? e.message : t("system.cert.uploadFailed"),
      );
    } finally {
      setBusy(false);
    }
  }

  return (
    <form
      className="net-custom"
      onSubmit={(e) => {
        e.preventDefault();
        void send();
      }}
    >
      <label>
        <span>{t("system.cert.certFile")}</span>
        <input
          type="file"
          accept=".pem,.crt,.cer"
          onChange={(e) => setCert(e.target.files?.[0] ?? null)}
        />
      </label>
      <label>
        <span>{t("system.cert.keyFile")}</span>
        <input
          type="file"
          accept=".pem,.key"
          onChange={(e) => setKey(e.target.files?.[0] ?? null)}
        />
      </label>
      {error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
      <div className="actions">
        <Button onClick={onCancel}>{t("common.cancel")}</Button>
        <button
          type="submit"
          className="btn primary"
          disabled={!cert || !key || busy}
        >
          {t("system.cert.use")}
        </button>
      </div>
    </form>
  );
}
