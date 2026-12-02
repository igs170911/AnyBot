import { useState } from "react";
import { ApiError, api, type HttpsStatus } from "../../../lib/api";

/** Upload a certificate chain and its key; used instead of AnyBot's own. */
export function CustomCertForm({
  onDone,
  onCancel,
}: {
  onDone: (s: HttpsStatus) => void;
  onCancel: () => void;
}) {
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
      setError(e instanceof ApiError ? e.message : "傳不上去");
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
        <span>憑證檔（含中繼憑證的 .pem 或 .crt）</span>
        <input
          type="file"
          accept=".pem,.crt,.cer"
          onChange={(e) => setCert(e.target.files?.[0] ?? null)}
        />
      </label>
      <label>
        <span>私鑰檔（.key 或 .pem）</span>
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
        <button type="button" className="btn" onClick={onCancel}>
          取消
        </button>
        <button
          type="submit"
          className="btn primary"
          disabled={!cert || !key || busy}
        >
          使用這張憑證
        </button>
      </div>
    </form>
  );
}
