import { useState } from "react";
import { useT } from "../../i18n";
import type { Previewable } from "./FilePreview";

/** Sound or film the browser plays; one it cannot play says so and leaves 「下載」 in the header. */
export function MediaView({ f, video }: { f: Previewable; video: boolean }) {
  const t = useT();
  const [broken, setBroken] = useState(false);
  if (broken) return <p className="fp-none">{t("outputs.preview.none")}</p>;
  return video ? (
    <video
      className="fp-video"
      src={f.viewUrl}
      controls
      onError={() => setBroken(true)}
    >
      <track kind="captions" />
    </video>
  ) : (
    <audio
      className="fp-audio"
      src={f.viewUrl}
      controls
      onError={() => setBroken(true)}
    >
      <track kind="captions" />
    </audio>
  );
}
