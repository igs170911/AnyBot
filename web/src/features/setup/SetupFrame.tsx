import type { ReactNode } from "react";
import { BRAND_BOT_COLOR } from "../../avatar/brand";
import { PixelBot } from "../../avatar/PixelBot";
import type { State } from "../../avatar/pix";
import { useT } from "../../i18n";
import "./setup.css";
import { Button } from "../../ui/Button";

const MOOD: Record<Step, State> = {
  1: "idle",
  2: "wait",
  3: "done",
  4: "done",
};

/** The three steps, then the recovery key shown last (4). */
export type Step = 1 | 2 | 3 | 4;

/** The centred column all three steps sit in: Bot, bars, title, content. */
export function SetupFrame({
  step,
  children,
}: {
  step: Step;
  children: ReactNode;
}) {
  const t = useT();
  return (
    <main className="setup">
      <div className="setup-col">
        <PixelBot
          shape="blob"
          color={BRAND_BOT_COLOR}
          state={MOOD[step]}
          scale={6}
        />
        <div
          className="setup-bars"
          role="img"
          aria-label={t("setup.stepOf", { step: Math.min(step, 3) })}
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
      <Button disabled={onBack === null} onClick={onBack ?? undefined}>
        {t("setup.back")}
      </Button>
      <Button disabled={nextDisabled} onClick={onNext} variant="primary">
        {nextLabel ?? t("setup.next")}
      </Button>
    </div>
  );
}
