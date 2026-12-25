import { Check, Copy } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { useT } from "../../i18n";
import { copyText } from "../../lib/clipboard";
import { secretsApi } from "../../lib/secretsApi";
import { Button } from "../../ui/Button";
import { RecoveryWords } from "../../ui/RecoveryWords";

/**
 * The last screen of the first run (FR-set-29): the 24 recovery words, once,
 * until 「我已經存好了」 or 「稍後再抄」 (then 「現在」 keeps a line about it). If they cannot be shown here (already saved before),
 * the chat opens; they stay on the security page.
 */
export function StepKey({ done }: { done: () => void }) {
  const t = useT();
  const [words, setWords] = useState<string[] | null>(null);
  const [copied, setCopied] = useState(false);
  const leave = useRef(done);
  leave.current = done;
  useEffect(() => {
    secretsApi
      .recoveryWords()
      .then(setWords)
      .catch(() => leave.current());
  }, []);

  async function copy() {
    setCopied(await copyText((words ?? []).join(" ")));
    setTimeout(() => setCopied(false), 1500);
  }

  async function saved() {
    await secretsApi.ackRecovery().catch(() => undefined);
    done();
  }

  if (!words) return null;
  return (
    <div className="setup-key">
      <RecoveryWords words={words} />
      <div className="setup-key-actions">
        <Button onClick={() => void copy()}>
          {copied ? <Check size={16} /> : <Copy size={16} />}
          {copied ? t("security.recovery.copied") : t("security.recovery.copy")}
        </Button>
        <Button variant="ghost" onClick={done}>
          {t("setup.keyLater")}
        </Button>
        <Button variant="primary" onClick={() => void saved()}>
          {t("security.recovery.saved")}
        </Button>
      </div>
    </div>
  );
}
