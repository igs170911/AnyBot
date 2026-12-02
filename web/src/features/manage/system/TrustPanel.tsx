import { Download } from "lucide-react";
import { useState } from "react";
import { Segmented } from "../../../ui/Segmented";
import {
  downloadFor,
  guessPlatform,
  PLATFORMS,
  type Platform,
  stepsAfterDownload,
} from "./https";

/** How to make one device trust AnyBot's root certificate, with a QR code for phones. */
export function TrustPanel({
  address,
  trusted,
}: {
  address: string;
  trusted: boolean;
}) {
  const [platform, setPlatform] = useState<Platform>(() =>
    guessPlatform(navigator.userAgent),
  );
  const file = downloadFor(platform);
  const steps = stepsAfterDownload(platform);
  return (
    <div className="net-trust">
      <div className="net-trust-head">
        <h4>讓裝置信任 AnyBot（每台一次）</h4>
        {trusted && <span className="net-chip ok">這台已信任</span>}
      </div>
      <Segmented
        label="裝置"
        value={platform}
        options={PLATFORMS}
        onChange={setPlatform}
      />
      <div className="net-trust-body">
        <ol className="net-steps">
          <li>
            <span className="net-get">
              <a className="btn" href={file.href} download>
                <Download size={14} aria-hidden="true" />
                {file.button}
              </a>
              <span className="sub">（{file.file}）</span>
            </span>
          </li>
          {steps.map((t) => (
            <li key={t}>{t}</li>
          ))}
          <li>
            重新打開 <code>{address}</code>
          </li>
        </ol>
        <figure className="net-qr">
          <img
            src={`/api/system/https/qr?kind=${file.kind}`}
            alt="下載根憑證的 QR code"
            width={132}
            height={132}
          />
          <figcaption className="sub">手機掃這個下載</figcaption>
        </figure>
      </div>
      <p className="sub net-note">
        裝置第一次打開時，比對網址列憑證的指紋跟上面一樣，就確定沒連錯台。
      </p>
    </div>
  );
}
