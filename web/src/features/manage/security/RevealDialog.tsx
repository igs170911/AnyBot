import { Check, Copy } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { type Key, t, useT } from "../../../i18n";
import { ApiError } from "../../../lib/api";
import { copyText } from "../../../lib/clipboard";
import { isEnter } from "../../../lib/ime";
import {
  type Revealed,
  type Secret,
  secretsApi,
} from "../../../lib/secretsApi";
import { Button } from "../../../ui/Button";
import { Dialog } from "../../../ui/Dialog";
import { TextField } from "../../../ui/TextField";
import { SecretValue } from "./SecretValue";

/** Values are dots; seeing them takes the login password again (FR-sec-19). */
export function RevealDialog({
  secret,
  onClose,
}: {
  secret: Secret;
  onClose: () => void;
}) {
  useT();
  const [password, setPassword] = useState("");
  const [error, setError] = useState("");
  const [shown, setShown] = useState<Revealed | null>(null);
  const [busy, setBusy] = useState(false);

  // The values are not kept on screen for long. The parent may pass a new
  // onClose on every render; the clock must not restart because of that.
  const close = useRef(onClose);
  close.current = onClose;
  useEffect(() => {
    if (!shown) return;
    const timer = setTimeout(() => close.current(), 60_000);
    return () => clearTimeout(timer);
  }, [shown]);

  async function show() {
    setBusy(true);
    setError("");
    try {
      setShown(await secretsApi.reveal(secret.id, password));
      setPassword("");
    } catch (e) {
      setError(e instanceof ApiError ? e.message : t("security.reveal.failed"));
    }
    setBusy(false);
  }

  const title = t("security.reveal.title", { name: secret.name });
  return (
    <Dialog
      title={title}
      label={title}
      onClose={onClose}
      confirm={{
        label: t("security.reveal.show"),
        disabled: busy || !password || shown !== null,
        onClick: () => void show(),
      }}
    >
      {shown ? (
        <Shown shown={shown} />
      ) : (
        <div className="secret-reveal-ask">
          <p className="sub">{t("security.reveal.ask")}</p>
          <TextField
            type="password"
            aria-label={t("security.recovery.password")}
            placeholder={t("security.recovery.password")}
            autoComplete="current-password"
            value={password}
            onChange={(e) => setPassword(e.target.value)}
            onKeyDown={(e) => {
              if (isEnter(e) && password && !busy) void show();
            }}
          />
          {error && (
            <p className="error" role="alert">
              {error}
            </p>
          )}
        </div>
      )}
    </Dialog>
  );
}

function Shown({ shown }: { shown: Revealed }) {
  const [copied, setCopied] = useState(false);
  const rows =
    typeof shown.value === "string"
      ? [[t("security.dialog.value"), shown.value] as const]
      : Object.entries(shown.value)
          .sort(([a], [b]) => order(a) - order(b))
          .map(([k, v]) => [label(k), [v].flat().join(", ")] as const)
          .filter(([, v]) => v !== "");
  return (
    <dl className="secret-values">
      {rows.map(([k, v]) => (
        <div key={k}>
          <dt>{k}</dt>
          <dd>
            <SecretValue text={v} />
          </dd>
        </div>
      ))}
      {shown.totp_code && (
        <div>
          <dt>{t("security.reveal.code")}</dt>
          <dd>
            <code className="secret-code">{shown.totp_code}</code>
            <Button
              size="sm"
              onClick={async () => {
                setCopied(await copyText(shown.totp_code ?? ""));
                setTimeout(() => setCopied(false), 1500);
              }}
            >
              {copied ? <Check size={16} /> : <Copy size={16} />}
              {copied
                ? t("security.recovery.copied")
                : t("security.recovery.copy")}
            </Button>
            <span className="sub">
              {t("security.reveal.codeLeft", { n: shown.totp_left ?? 0 })}
            </span>
          </dd>
        </div>
      )}
    </dl>
  );
}

const LABELS: Record<string, Key> = {
  sites: "security.login.sites",
  username: "security.login.username",
  password: "security.login.password",
  totp: "security.login.totp",
  number: "security.card.number",
  expiry: "security.card.expiry",
  cvv: "security.card.cvv",
  holder: "security.card.holder",
  billing: "security.card.billing",
  name: "security.contact.name",
  address: "security.contact.address",
  phone: "security.contact.phone",
  email: "security.contact.email",
};

const order = (key: string) => Object.keys(LABELS).indexOf(key);

function label(key: string): string {
  const k = LABELS[key];
  return k ? t(k) : key;
}
