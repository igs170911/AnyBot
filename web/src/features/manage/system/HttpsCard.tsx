import {
  Check,
  Copy,
  ExternalLink,
  Lock,
  LockOpen,
  TriangleAlert,
  Upload,
} from "lucide-react";
import { useEffect, useState } from "react";
import { type Key, useT } from "../../../i18n";
import { api, type HttpsStatus } from "../../../lib/api";
import { copyText } from "../../../lib/clipboard";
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
export function HttpsCard() {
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
      <section className="card net">
        <h3>{t("system.https.title")}</h3>
        {error && (
          <p className="error" role="alert">
            {error}
          </p>
        )}
      </section>
    );
  }

  const trusted = location.protocol === "https:" && window.isSecureContext;
  const address = httpsAddress(status.addresses, location.host);
  return (
    <section className="card net">
      <div className="net-head">
        {status.enabled ? <Lock size={16} /> : <LockOpen size={16} />}
        <h3>{t("system.https.title")}</h3>
        {status.enabled ? (
          <>
            <span className="net-chip ok">
              <Check size={12} aria-hidden="true" />
              https
            </span>
            <Toggle
              label="https"
              on
              onChange={() => run(() => api.setHttps(false))}
            />
          </>
        ) : (
          <span className="net-chip">http</span>
        )}
      </div>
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
    </section>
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
      <div className="net-warn">
        <TriangleAlert size={16} aria-hidden="true" />
        <ul>
          {BLOCKED.map((k) => (
            <li key={k}>{t(k)}</li>
          ))}
        </ul>
      </div>
      <div className="net-switch">
        <div>
          <div>https</div>
          <div className="sub">{t("system.https.switchHelp")}</div>
        </div>
        <Toggle label="https" on={false} onChange={() => !busy && onEnable()} />
      </div>
      <button type="button" className="net-link" onClick={onCustom}>
        <Upload size={14} aria-hidden="true" />
        {t("system.https.custom")}
      </button>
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
            <ExternalLink size={14} aria-hidden="true" />
            {t("system.https.goHttps")}
          </Button>
        </p>
      )}
      <dl className="net-rows">
        <dt>{t("system.https.address")}</dt>
        <dd className="mono">
          <AddressList addresses={status.addresses} />
        </dd>
        <dt>{t("system.https.siteCert")}</dt>
        <dd>
          {status.custom && t("system.https.yourCert")}
          {status.site_expires_ms !== null &&
            expiryText(status.site_expires_ms)}
          {!status.custom && t("system.https.autoRenew")}
          {status.custom && (
            <button type="button" className="net-link inline" onClick={onDrop}>
              {t("system.https.useOwn")}
            </button>
          )}
        </dd>
        {!status.custom && print && (
          <>
            <dt>{t("system.https.fingerprint")}</dt>
            <dd>
              <span className="mono" title={print}>
                {shortFingerprint(print)}
              </span>
              <button
                type="button"
                className="net-link inline"
                onClick={() => onCopy(print)}
              >
                <Copy size={12} aria-hidden="true" />
                {copied ? t("system.https.copied") : t("system.https.copy")}
              </button>
            </dd>
          </>
        )}
      </dl>
      {!status.custom && <TrustPanel address={address} trusted={trusted} />}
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
        <details className="net-more">
          <summary>{t("system.https.others", { n: rest.length })}</summary>
          {rest.map((a) => (
            <span key={a}>{a}</span>
          ))}
        </details>
      ) : null}
    </>
  );
}
