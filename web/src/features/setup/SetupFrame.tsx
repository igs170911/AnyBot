import type { ReactNode } from "react";
import { PixelBot } from "../../avatar/PixelBot";
import type { State } from "../../avatar/pix";
import { useT } from "../../i18n";
import "./setup.css";

const MOOD: Record<1 | 2 | 3, State> = { 1: "idle", 2: "wait", 3: "done" };

/** The centred column all three steps sit in: Bot, bars, title, content. */
export function SetupFrame({
  step,
  children,
}: {
  step: 1 | 2 | 3;
  children: ReactNode;
}) {
  const t = useT();
  return (
    <main className="setup">
      <div className="setup-col">
        <PixelBot shape="blob" color="#c06244" state={MOOD[step]} scale={6} />
        <div
          className="setup-bars"
          role="img"
          aria-label={t("setup.stepOf", { step })}
        >
          {[1, 2, 3].map((n) => (
            <i key={n} className={n <= step ? "on" : ""} />
          ))}
        </div>
        <h1>{t(`setup.step${step}Title`)}</h1>
        <p className="setup-sub">{t(`setup.step${step}Sub`)}</p>
        {children}
      </div>
    </main>
  );
}

/** 上一步 and 下一步 under the content. */
export function SetupNav({
  onBack,
  onNext,
  nextLabel,
  nextDisabled,
}: {
  onBack: (() => void) | null;
  onNext: () => void;
  nextLabel?: string;
  nextDisabled: boolean;
}) {
  const t = useT();
  return (
    <div className="setup-nav">
      <button
        type="button"
        className="btn"
        disabled={onBack === null}
        onClick={onBack ?? undefined}
      >
        {t("setup.back")}
      </button>
      <button
        type="button"
        className="btn primary"
        disabled={nextDisabled}
        onClick={onNext}
      >
        {nextLabel ?? t("setup.next")}
      </button>
    </div>
  );
}
