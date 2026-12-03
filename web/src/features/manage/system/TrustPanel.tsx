import { Download } from "lucide-react";
import { useState } from "react";
import { useT } from "../../../i18n";
import { Segmented } from "../../../ui/Segmented";
import { StatusPill } from "../../../ui/StatusPill";
import {
  downloadFor,
  guessPlatform,
  type Platform,
  platforms,
  stepsAfterDownload,
} from "./https";
import { MARK, WithCode } from "./WithCode";

/** How to make one device trust AnyBot's root certificate, with a QR code for phones. */
export function TrustPanel({
  address,
  trusted,
}: {
  address: string;
  trusted: boolean;
}) {
  const t = useT();
  const [platform, setPlatform] = useState<Platform>(() =>
    guessPlatform(navigator.userAgent),
  );
  const file = downloadFor(platform);
  const steps = stepsAfterDownload(platform);
  return (
    <div className="net-trust">
      <div className="net-trust-head">
        <h3>{t("system.trust.title")}</h3>
        {trusted && (
          <StatusPill status="ok">{t("system.trust.trusted")}</StatusPill>
        )}
      </div>
      <Segmented
        label={t("system.trust.device")}
        value={platform}
        options={platforms()}
        onChange={setPlatform}
      />
      <div className="net-trust-body">
        <ol className="net-steps">
          <li>
            <span className="net-get">
              <a className="btn" href={file.href} download>
                <Download size={16} aria-hidden="true" />
                {file.button}
              </a>
              <span className="sub">
                {t("system.trust.fileNote", { file: file.file })}
              </span>
            </span>
          </li>
          {steps.map((step) => (
            <li key={step}>{step}</li>
          ))}
          <li>
            <WithCode
              text={t("system.trust.reopen", { address: MARK })}
              code={address}
            />
          </li>
        </ol>
        <figure className="net-qr">
          <img
            src={`/api/system/https/qr?kind=${file.kind}`}
            alt={t("system.trust.qrAlt")}
            width={132}
            height={132}
          />
          <figcaption className="sub">{t("system.trust.scan")}</figcaption>
        </figure>
      </div>
      <p className="sub net-note">{t("system.trust.note")}</p>
    </div>
  );
}
