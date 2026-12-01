import type { ReactNode } from "react";
import { PixelBot } from "../../avatar/PixelBot";
import type { State } from "../../avatar/pix";
import { STEP_TEXT } from "./setupState";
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
  const text = STEP_TEXT[step];
  return (
    <main className="setup">
      <div className="setup-col">
        <PixelBot shape="blob" color="#c06244" state={MOOD[step]} scale={6} />
        <div
          className="setup-bars"
          role="img"
          aria-label={`第 ${step} 步，共 3 步`}
        >
          {[1, 2, 3].map((n) => (
            <i key={n} className={n <= step ? "on" : ""} />
          ))}
        </div>
        <h1>{text.title}</h1>
        <p className="setup-sub">{text.sub}</p>
        {children}
      </div>
    </main>
  );
}

/** 上一步 and 下一步 under the content. */
export function SetupNav({
  onBack,
  onNext,
  nextLabel = "下一步",
  nextDisabled,
}: {
  onBack: (() => void) | null;
  onNext: () => void;
  nextLabel?: string;
  nextDisabled: boolean;
}) {
  return (
    <div className="setup-nav">
      <button
        type="button"
        className="btn"
        disabled={onBack === null}
        onClick={onBack ?? undefined}
      >
        上一步
      </button>
      <button
        type="button"
        className="btn primary"
        disabled={nextDisabled}
        onClick={onNext}
      >
        {nextLabel}
      </button>
    </div>
  );
}
