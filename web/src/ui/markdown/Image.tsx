import {
  ChevronLeft,
  ChevronRight,
  ImageDown,
  Image as ImageIcon,
  X,
} from "lucide-react";
import { createContext, useContext, useEffect, useState } from "react";
import { useT } from "../../i18n";
import { isEscape } from "../../lib/ime";

/** Lets an image ask the surrounding reply to open the lightbox. */
export const GalleryContext = createContext<(src: string) => void>(() => {});

/** Same-origin addresses (such as /api/...) load by themselves. */
export function isSameOrigin(src: string): boolean {
  if (src.startsWith("//")) return false;
  if (src.startsWith("/")) return true;
  try {
    return new URL(src, window.location.href).origin === window.location.origin;
  } catch {
    return false;
  }
}

function domainOf(src: string): string {
  try {
    return new URL(src).hostname;
  } catch {
    return "";
  }
}

/** An image in a reply. External ones wait for a click before any request. */
export function Image(props: { src?: string; alt?: string }) {
  const t = useT();
  const { src, alt = "" } = props;
  const [loaded, setLoaded] = useState(false);
  const [gone, setGone] = useState(false);
  const open = useContext(GalleryContext);
  if (gone || !src || !/^(https?:|\/)/i.test(src)) {
    return <span className="md-img-off">{alt}</span>;
  }
  const show = isSameOrigin(src) || loaded;
  if (!show) {
    return (
      <button
        type="button"
        className="md-img-card"
        onClick={() => setLoaded(true)}
      >
        <ImageDown size={16} />
        <span>{t("ui.md.externalImage", { domain: domainOf(src) })}</span>
      </button>
    );
  }
  return (
    <span className="md-fig">
      <button type="button" className="md-img-btn" onClick={() => open(src)}>
        <img
          className="md-img"
          src={src}
          alt={alt}
          loading="lazy"
          referrerPolicy="no-referrer"
          onError={() => setGone(true)}
        />
      </button>
      {alt ? (
        <span className="md-cap">
          <ImageIcon size={12} />
          <span>{alt}</span>
        </span>
      ) : null}
    </span>
  );
}

/** A full-screen view of one image of a reply; Esc closes, arrows switch. */
export function Lightbox(props: {
  srcs: string[];
  index: number;
  onIndex: (i: number) => void;
  onClose: () => void;
}) {
  const { srcs, index, onIndex, onClose } = props;
  const t = useT();
  const n = srcs.length;
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (isEscape(e)) onClose();
      else if (e.key === "ArrowLeft" && n > 1) onIndex((index + n - 1) % n);
      else if (e.key === "ArrowRight" && n > 1) onIndex((index + 1) % n);
    };
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, [index, n, onIndex, onClose]);
  return (
    <div
      className="md-lightbox"
      role="dialog"
      aria-modal="true"
      aria-label={t("ui.md.image")}
    >
      <button
        type="button"
        className="md-lb-backdrop"
        aria-label={t("common.close")}
        onClick={onClose}
      />
      <img src={srcs[index]} alt="" referrerPolicy="no-referrer" />
      <button
        type="button"
        className="md-lb-btn close"
        aria-label={t("common.close")}
        onClick={onClose}
      >
        <X size={20} />
      </button>
      {n > 1 ? (
        <>
          <button
            type="button"
            className="md-lb-btn prev"
            aria-label={t("ui.md.prev")}
            onClick={(e) => {
              e.stopPropagation();
              onIndex((index + n - 1) % n);
            }}
          >
            <ChevronLeft size={22} />
          </button>
          <button
            type="button"
            className="md-lb-btn next"
            aria-label={t("ui.md.next")}
            onClick={(e) => {
              e.stopPropagation();
              onIndex((index + 1) % n);
            }}
          >
            <ChevronRight size={22} />
          </button>
        </>
      ) : null}
    </div>
  );
}
