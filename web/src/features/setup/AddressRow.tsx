import { CircleAlert, CircleCheck, RefreshCw } from "lucide-react";
import { useState } from "react";
import { useT } from "../../i18n";
import { ApiError, api, type TestResult } from "../../lib/api";

/** The test button and its answer, for a service typed in by address. */
export function TestLine({
  url,
  protocol,
  keyText,
  autoResult,
  onPassed,
}: {
  url: string;
  protocol: string;
  keyText?: string;
  /** An answer already known (the scan tested what it found). */
  autoResult?: TestResult | null;
  onPassed: (ok: boolean) => void;
}) {
  const [own, setOwn] = useState<TestResult | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const t = useT();
  const result = own ?? autoResult ?? null;

  async function test() {
    setBusy(true);
    setError("");
    try {
      const r = await api.testAddress(url, protocol, keyText);
      setOwn(r);
      onPassed(r.ok);
    } catch (e) {
      setError(e instanceof ApiError ? e.message : t("setup.testFailed"));
      onPassed(false);
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="setup-test">
      <button
        type="button"
        className="btn"
        disabled={busy || !url.trim()}
        onClick={test}
      >
        <RefreshCw size={15} />
        {t("setup.testConnection")}
      </button>
      {result?.ok === true && (
        <span className="msg ok">
          <CircleCheck size={16} />
          {t("setup.connected", { n: result.models.length })}
        </span>
      )}
      {result?.ok === false && (
        <span className="msg bad">
          <CircleAlert size={16} />
          {result.error.message}
        </span>
      )}
      {error && <span className="msg bad">{error}</span>}
    </div>
  );
}
