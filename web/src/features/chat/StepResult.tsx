import { useEffect, useState } from "react";
import { t } from "../../i18n";
import { api } from "../../lib/api";
import type { DiffDetail, StepLine } from "../../lib/chatTypes";
import { codedText } from "../../lib/codedText";
import { promptText } from "./stepPrompt";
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

function Diff({ d }: { d: DiffDetail }) {
  return (
    <div className="step-diff">
      <div className="step-diff-head">
        <b>
          {t(d.created ? "stepResult.created" : "stepResult.changed", {
            path: d.path,
          })}
        </b>
        {d.diff ? (
          <>
            <span className="diff-add">
              {t("stepResult.added", { n: d.added })}
            </span>
            <span className="diff-del">
              {t("stepResult.removed", { n: d.removed })}
            </span>
          </>
        ) : null}
      </div>
      {d.diff ? (
        <pre className="step-diff-body">
          {diffLines(d.diff).map((l) => (
            <span key={l.id} className={`diff-line diff-${l.kind}`}>
              {l.text}
              {"\n"}
            </span>
          ))}
        </pre>
      ) : null}
      {d.cut ? <p className="step-diff-cut">{t("stepResult.cut")}</p> : null}
    </div>
  );
}

/** The whole prompt of a step, read when the step is opened. */
function Prompt({ threadId, seq }: { threadId: number; seq: number }) {
  const [text, setText] = useState<string | null | undefined>(undefined);
  useEffect(() => {
    let live = true;
    api
      .stepPrompt(threadId, seq)
      .then((p) => live && setText(promptText(p)))
      .catch(() => live && setText(null));
    return () => {
      live = false;
    };
  }, [threadId, seq]);
  let body = text;
  if (text === undefined) body = t("stepResult.promptLoading");
  else if (text === null) body = t("stepResult.promptGone");
  return (
    <div className="step-prompt">
      <b>{t("stepResult.prompt")}</b>
      <pre className="step-prompt-text">{body}</pre>
    </div>
  );
}

/** A result of which the page sent only the start: the rest is read when it is opened. */
function useWholeResult(
  step: StepLine,
  threadId?: number | null,
): string | null {
  const [whole, setWhole] = useState<string | null>(null);
  const { cut, seq } = step;
  useEffect(() => {
    if (!cut || !threadId) return;
    let live = true;
    api
      .stepResult(threadId, seq)
      .then((r) => live && setWhole(r.result))
      .catch(() => undefined);
    return () => {
      live = false;
    };
  }, [cut, threadId, seq]);
  return whole ?? step.result;
}

function Outcome({
  step,
  threadId,
}: {
  step: StepLine;
  threadId?: number | null;
}) {
  const result = useWholeResult(step, threadId);
  if (step.detail?.kind === "diff") return <Diff d={step.detail} />;
  if (step.state === "running") {
    return (
      <pre className="step-result" data-live>
        {codedText(step.live) || t("stepResult.waiting")}
      </pre>
    );
  }
  if (!result) return null;
  return (
    <pre className="step-result" data-cut={step.cut && result === step.result}>
      {step.cut && result === step.result ? `${result}…` : result}
    </pre>
  );
}

/** What an opened step shows: a diff, the output so far, or the result, then its prompt. */
export function StepResult({
  step,
  threadId,
}: {
  step: StepLine;
  threadId?: number | null;
}) {
  return (
    <>
      <Outcome step={step} threadId={threadId} />
      {threadId ? <Prompt threadId={threadId} seq={step.seq} /> : null}
    </>
  );
}
