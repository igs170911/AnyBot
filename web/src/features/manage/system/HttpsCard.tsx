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
import { ApiError, api, type HttpsStatus } from "../../../lib/api";
import { copyText } from "../../../lib/clipboard";
import { Toggle } from "../../../ui/Toggle";
import { CustomCertForm } from "./CustomCertForm";
import {
  expiryText,
  httpsAddress,
  httpsVersionOf,
  orderAddresses,
  shortFingerprint,
} from "./https";
import "./https.css";
import { TrustPanel } from "./TrustPanel";

const BLOCKED = [
  "安裝成 App（獨立視窗、Dock 圖示、加入主畫面）",
  "系統通知（App 關掉也收得到）",
  "直接複製到剪貼簿（現在用替代方法）",
];

/** 「連線」: http or https, and how a device learns to trust AnyBot. */
export function HttpsCard() {
  const [status, setStatus] = useState<HttpsStatus | null>(null);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const [form, setForm] = useState(false);
  const [copied, setCopied] = useState(false);

  useEffect(() => {
    api
      .httpsStatus()
      .then(setStatus)
      .catch(() => setError("讀不到連線設定"));
  }, []);

  async function run(action: () => Promise<HttpsStatus>) {
    setBusy(true);
    setError("");
    try {
      setStatus(await action());
      setForm(false);
    } catch (e) {
      setError(e instanceof ApiError ? e.message : "沒有成功");
    } finally {
      setBusy(false);
    }
  }

  async function copyPrint(text: string) {
    setCopied(await copyText(text));
    setTimeout(() => setCopied(false), 1500);
  }

  if (!status) {
    return (
      <section className="card net">
        <h3>連線</h3>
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
        <h3>連線</h3>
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
  return (
    <>
      <p className="sub net-lead">
        現在用 <code>{`${location.protocol}//${location.host}`}</code>{" "}
        連線。區網內沒問題，但瀏覽器在 http 下不給這些功能：
      </p>
      <div className="net-warn">
        <TriangleAlert size={16} aria-hidden="true" />
        <ul>
          {BLOCKED.map((t) => (
            <li key={t}>{t}</li>
          ))}
        </ul>
      </div>
      <div className="net-switch">
        <div>
          <div>https</div>
          <div className="sub">
            AnyBot 自己發憑證；每台裝置信任一次就好，之後到期、換 IP 都自動處理
          </div>
        </div>
        <Toggle label="https" on={false} onChange={() => !busy && onEnable()} />
      </div>
      <button type="button" className="net-link" onClick={onCustom}>
        <Upload size={14} aria-hidden="true" />
        改用我自己的憑證（例如 Tailscale、自己的網域）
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
  const print = status.root_fingerprint_sha256;
  const onHttp = location.protocol === "http:";
  return (
    <>
      {onHttp && (
        <p className="net-go">
          https 開好了，新網址是 <code>{address}</code>
          <button
            type="button"
            className="btn"
            onClick={() => location.assign(httpsVersionOf(location))}
          >
            <ExternalLink size={14} aria-hidden="true" />
            前往 https 網址
          </button>
        </p>
      )}
      <dl className="net-rows">
        <dt>網址</dt>
        <dd className="mono">
          <AddressList addresses={status.addresses} />
        </dd>
        <dt>網站憑證</dt>
        <dd>
          {status.custom && "你上傳的憑證，"}
          {status.site_expires_ms !== null &&
            expiryText(status.site_expires_ms)}
          {!status.custom && "，快到期會自動重發"}
          {status.custom && (
            <button type="button" className="net-link inline" onClick={onDrop}>
              改回 AnyBot 自己發的
            </button>
          )}
        </dd>
        {!status.custom && print && (
          <>
            <dt>根憑證指紋</dt>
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
                {copied ? "已複製" : "複製"}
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
  const [first, ...rest] = orderAddresses(props.addresses, location.hostname);
  return (
    <>
      {first ? <span>{first}</span> : null}
      {rest.length > 0 ? (
        <details className="net-more">
          <summary>其他位址（{rest.length}）</summary>
          {rest.map((a) => (
            <span key={a}>{a}</span>
          ))}
        </details>
      ) : null}
    </>
  );
}
