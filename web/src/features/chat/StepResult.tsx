import { t } from "../../i18n";
import type { StepDetail, StepLine } from "../../lib/chatTypes";
import "./stepResult.css";

/** The lines of a unified diff, without its two file header lines. */
export function diffLines(
  diff: string,
): { id: number; kind: string; text: string }[] {
  return diff
    .split("\n")
    .filter((l) => !l.startsWith("--- ") && !l.startsWith("+++ "))
    .filter((l, i, all) => l !== "" || i < all.length - 1)
    .map((text, id) => {
      let kind = "ctx";
      if (text.startsWith("@@")) kind = "hunk";
      else if (text.startsWith("+")) kind = "add";
      else if (text.startsWith("-")) kind = "del";
      return { id, kind, text };
    });
}

function Diff({ d }: { d: StepDetail }) {
  return (
    <div className="step-diff">
      <div className="step-diff-head">
        <b>
          {t(d.created ? "stepResult.created" : "stepResult.changed", {
            path: d.path,
          })}
        </b>
        <span className="diff-add">
          {t("stepResult.added", { n: d.added })}
        </span>
        <span className="diff-del">
          {t("stepResult.removed", { n: d.removed })}
        </span>
      </div>
      <pre className="step-diff-body">
        {diffLines(d.diff).map((l) => (
          <span key={l.id} className={`diff-line diff-${l.kind}`}>
            {l.text}
            {"\n"}
          </span>
        ))}
      </pre>
      {d.cut ? <p className="step-diff-cut">{t("stepResult.cut")}</p> : null}
    </div>
  );
}

/** What an opened step shows: a diff, the output so far, or the result. */
export function StepResult({ step }: { step: StepLine }) {
  if (step.detail?.kind === "diff") return <Diff d={step.detail} />;
  if (step.state === "running") {
    return (
      <pre className="step-result" data-live>
        {step.live || t("stepResult.waiting")}
      </pre>
    );
  }
  return step.result ? <pre className="step-result">{step.result}</pre> : null;
}
