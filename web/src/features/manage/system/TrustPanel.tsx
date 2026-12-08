import { Copy, Download } from "lucide-react";
import { useState } from "react";
import { useT } from "../../../i18n";
import { copyText } from "../../../lib/clipboard";
import { IconButton } from "../../../ui/IconButton";
import { Segmented } from "../../../ui/Segmented";
import { StatusPill } from "../../../ui/StatusPill";
import {
  downloadFor,
  guessPlatform,
  macCommand,
  type Platform,
  platforms,
  stepsAfterDownload,
} from "./https";
import { MARK, WithCode } from "./WithCode";

/** How to make one device trust AnyBot's root certificate, with a QR code for phones. */
export function TrustPanel({
  address,
  trusted,
  fingerprint,
}: {
  address: string;
  trusted: boolean;
  fingerprint: string | null;
}) {
  const t = useT();
  const [platform, setPlatform] = useState<Platform>(() =>
    guessPlatform(navigator.userAgent),
  );
  const file = downloadFor(platform);
  const steps = stepsAfterDownload(platform);
  // a Mac trusts the root with one Terminal line; the file is for the other devices
  const command =
    platform === "mac" && fingerprint
      ? macCommand(location.origin, fingerprint)
      : null;
  const [copied, setCopied] = useState(false);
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
          {command ? (
            <li>
              {t("system.trust.macCommand")}
              <span className="net-command">
                <code>{command}</code>
                <IconButton
                  icon={Copy}
                  label={
                    copied
                      ? t("system.trust.copiedCommand")
                      : t("system.trust.copyCommand")
                  }
                  onClick={() => void copyText(command).then(setCopied)}
                />
              </span>
            </li>
          ) : (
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
          )}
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
