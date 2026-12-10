import { Copy, ExternalLink, Upload } from "lucide-react";
import { type ReactNode, useEffect, useState } from "react";
import { type Key, useT } from "../../../i18n";
import { api, type HttpsStatus } from "../../../lib/api";
import { copyText } from "../../../lib/clipboard";
import { Disclosure } from "../../../ui/Disclosure";
import { FieldRow } from "../../../ui/FieldRow";
import { Note } from "../../../ui/Note";
import { Section } from "../../../ui/Section";
import { StatusPill } from "../../../ui/StatusPill";
import { Tag } from "../../../ui/Tag";
import { Toggle } from "../../../ui/Toggle";
import { saving } from "../../../ui/toastStore";
import { CustomCertForm } from "./CustomCertForm";
import {
  expiryText,
  httpsAddress,
  httpsVersionOf,
  orderAddresses,
  shortFingerprint,
} from "./https";
import "./https.css";
import { Button } from "../../../ui/Button";
import { TrustPanel } from "./TrustPanel";
import { MARK, WithCode } from "./WithCode";

const BLOCKED: Key[] = [
  "system.https.blockedInstall",
  "system.https.blockedNotify",
  "system.https.blockedCopy",
];

/** 「連線」: http or https (the `server.https` setting, through /api/https), and how a device learns to trust AnyBot. */
export function HttpsCard({ children }: { children?: ReactNode }) {
  const t = useT();
  const [status, setStatus] = useState<HttpsStatus | null>(null);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const [form, setForm] = useState(false);
  const [copied, setCopied] = useState(false);

  useEffect(() => {
    api
      .httpsStatus()
      .then(setStatus)
      .catch(() => setError(t("system.https.loadFailed")));
  }, [t]);

  async function run(action: () => Promise<HttpsStatus>) {
    setBusy(true);
    setError("");
    const next = await saving(action);
    if (next) {
      setStatus(next);
      setForm(false);
    }
    setBusy(false);
  }

  async function copyPrint(text: string) {
    setCopied(await copyText(text));
    setTimeout(() => setCopied(false), 1500);
  }

  if (!status) {
    return (
      <Section title={t("system.https.title")}>
        {error && (
          <p className="error" role="alert">
            {error}
          </p>
        )}
        {children}
      </Section>
    );
  }

  const trusted = location.protocol === "https:" && window.isSecureContext;
  const address = httpsAddress(status.addresses, location.host);
  return (
    <Section
      title={t("system.https.title")}
      action={
        status.enabled ? (
          <>
            <StatusPill status="ok">https</StatusPill>
            <Toggle
              label="https"
              on
              onChange={() => run(() => api.setHttps(false))}
            />
          </>
        ) : (
          <Tag>http</Tag>
        )
      }
    >
      {status.enabled ? (
        <On
          status={status}
          address={address}
          trusted={trusted}
          copied={copied}
          onCopy={copyPrint}
          onDrop={() => run(() => api.dropCert())}
        />
      ) : (
        <Off
          busy={busy}
          onEnable={() => run(() => api.setHttps(true))}
          onCustom={() => setForm(true)}
        />
      )}
      {form && (
        <CustomCertForm
          onDone={(s) => {
            setStatus(s);
            setForm(false);
          }}
          onCancel={() => setForm(false)}
        />
      )}
      {error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
      {children}
    </Section>
  );
}

function Off({
  busy,
  onEnable,
  onCustom,
}: {
  busy: boolean;
  onEnable: () => void;
  onCustom: () => void;
}) {
  const t = useT();
  return (
    <>
      <p className="sub net-lead">
        <WithCode
          text={t("system.https.using", { url: MARK })}
          code={`${location.protocol}//${location.host}`}
        />
      </p>
      <Note>
        <ul className="net-list">
          {BLOCKED.map((k) => (
            <li key={k}>{t(k)}</li>
          ))}
        </ul>
      </Note>
      <FieldRow label="https">
        <span className="sub">{t("system.https.switchHelp")}</span>
        <Toggle label="https" on={false} onChange={() => !busy && onEnable()} />
      </FieldRow>
      <div>
        <Button variant="ghost" size="sm" onClick={onCustom}>
          <Upload size={16} aria-hidden="true" />
          {t("system.https.custom")}
        </Button>
      </div>
    </>
  );
}

function On({
  status,
  address,
  trusted,
  copied,
  onCopy,
  onDrop,
}: {
  status: HttpsStatus;
  address: string;
  trusted: boolean;
  copied: boolean;
  onCopy: (text: string) => void;
  onDrop: () => void;
}) {
  const t = useT();
  const print = status.root_fingerprint_sha256;
  const onHttp = location.protocol === "http:";
  return (
    <>
      {onHttp && (
        <p className="net-go">
          <WithCode
            text={t("system.https.ready", { address: MARK })}
            code={address}
          />
          <Button onClick={() => location.assign(httpsVersionOf(location))}>
            <ExternalLink size={16} aria-hidden="true" />
            {t("system.https.goHttps")}
          </Button>
        </p>
      )}
      <FieldRow label={t("system.https.address")}>
        <span className="mono">
          <AddressList addresses={status.addresses} />
        </span>
      </FieldRow>
      <FieldRow label={t("system.https.siteCert")}>
        {status.custom && t("system.https.yourCert")}
        {status.site_expires_ms !== null && expiryText(status.site_expires_ms)}
        {!status.custom && t("system.https.autoRenew")}
        {status.custom && (
          <Button variant="ghost" size="sm" onClick={onDrop}>
            {t("system.https.useOwn")}
          </Button>
        )}
      </FieldRow>
      {!status.custom && print && (
        <FieldRow label={t("system.https.fingerprint")}>
          <span className="mono" title={print}>
            {shortFingerprint(print)}
          </span>
          <Button variant="ghost" size="sm" onClick={() => onCopy(print)}>
            <Copy size={16} aria-hidden="true" />
            {copied ? t("system.https.copied") : t("system.https.copy")}
          </Button>
        </FieldRow>
      )}
      {!status.custom && (
        <TrustPanel address={address} trusted={trusted} fingerprint={print} />
      )}
    </>
  );
}

/** The likeliest address, the others folded away (a host can have many: Docker, VPNs). */
function AddressList(props: { addresses: string[] }) {
  const t = useT();
  const [first, ...rest] = orderAddresses(props.addresses, location.hostname);
  return (
    <>
      {first ? <span>{first}</span> : null}
      {rest.length > 0 ? (
        <Disclosure title={t("system.https.others", { n: rest.length })}>
          {rest.map((a) => (
            <span className="net-addr" key={a}>
              {a}
            </span>
          ))}
        </Disclosure>
      ) : null}
    </>
  );
}
