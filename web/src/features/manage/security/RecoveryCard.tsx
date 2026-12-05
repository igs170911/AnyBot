import { Check, Copy } from "lucide-react";
import { useState } from "react";
import { t, useT } from "../../../i18n";
import { ApiError } from "../../../lib/api";
import { copyText } from "../../../lib/clipboard";
import { codedText } from "../../../lib/codedText";
import { secretsApi } from "../../../lib/secretsApi";
import { Button } from "../../../ui/Button";
import { Disclosure } from "../../../ui/Disclosure";
import { RecoveryWords } from "../../../ui/RecoveryWords";
import { Section } from "../../../ui/Section";
import { TextArea } from "../../../ui/TextArea";
import { TextField } from "../../../ui/TextField";
import { saving } from "../../../ui/toastStore";

/** 還原金鑰: 24 words shown once at first setup, again after the password; and the way back in. */
export function RecoveryCard({
  acknowledged,
  locked,
  onChanged,
}: {
  acknowledged: boolean;
  locked: string | null;
  onChanged: () => void;
}) {
  useT();
  const [words, setWords] = useState<string[] | null>(null);
  const [asking, setAsking] = useState(false);
  const [password, setPassword] = useState("");
  const [copied, setCopied] = useState(false);
  const [error, setError] = useState("");
  const restoring = locked !== null;
  const [typed, setTyped] = useState("");

  async function show(pw?: string) {
    setError("");
    try {
      setWords(await secretsApi.recoveryWords(pw));
      setAsking(false);
      setPassword("");
    } catch (e) {
      setError(
        e instanceof ApiError ? e.message : t("security.recovery.loadFailed"),
      );
    }
  }

  async function copy() {
    setCopied(await copyText((words ?? []).join(" ")));
    setTimeout(() => setCopied(false), 1500);
  }

  async function saved() {
    await secretsApi.ackRecovery();
    setWords(null);
    onChanged();
  }

  async function restore() {
    const ok = await saving(async () => {
      await secretsApi.restoreRecovery(typed);
      return true;
    });
    if (ok) {
      setTyped("");
      onChanged();
    }
  }

  return (
    <Section
      title={t("security.recovery.title")}
      hint={t("security.recovery.blurb")}
    >
      {locked && (
        <p className="error" role="alert">
          {t("security.recovery.locked", { reason: codedText(locked) })}
        </p>
      )}
      {!acknowledged && !words && (
        <div>
          <Button variant="primary" onClick={() => show()}>
            {t("security.recovery.show")}
          </Button>
        </div>
      )}
      {acknowledged && !words && !asking && (
        <div>
          <Button onClick={() => setAsking(true)}>
            {t("security.recovery.again")}
          </Button>
        </div>
      )}
      {asking && (
        <form
          className="recovery-ask"
          onSubmit={(e) => {
            e.preventDefault();
            show(password);
          }}
        >
          <TextField
            type="password"
            aria-label={t("security.recovery.password")}
            placeholder={t("security.recovery.password")}
            autoComplete="current-password"
            value={password}
            onChange={(e) => setPassword(e.target.value)}
          />
          <Button variant="primary" type="submit" disabled={!password}>
            {t("security.recovery.showBtn")}
          </Button>
          <Button onClick={() => setAsking(false)}>
            {t("security.recovery.cancel")}
          </Button>
        </form>
      )}
      {words && (
        <>
          <RecoveryWords words={words} />
          <div className="actions">
            <Button onClick={copy}>
              {copied ? <Check size={16} /> : <Copy size={16} />}
              {copied
                ? t("security.recovery.copied")
                : t("security.recovery.copy")}
            </Button>
            {acknowledged ? (
              <Button onClick={() => setWords(null)}>
                {t("security.recovery.hideWords")}
              </Button>
            ) : (
              <Button variant="primary" onClick={saved}>
                {t("security.recovery.saved")}
              </Button>
            )}
          </div>
        </>
      )}
      {error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
      <Disclosure
        title={t("security.recovery.restoreSummary")}
        defaultOpen={restoring}
      >
        <div className="recovery-restore">
          <TextArea
            aria-label={t("security.recovery.wordsLabel")}
            rows={3}
            placeholder={t("security.recovery.wordsPlaceholder")}
            value={typed}
            onChange={(e) => setTyped(e.target.value)}
          />
          <div className="actions">
            <Button
              variant="primary"
              disabled={!typed.trim()}
              onClick={restore}
            >
              {t("security.recovery.unlock")}
            </Button>
          </div>
        </div>
      </Disclosure>
    </Section>
  );
}
