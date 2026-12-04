import { useState } from "react";
import { t, useT } from "../../../i18n";
import { gateApi, type Phase, type TriedText } from "../../../lib/gateApi";
import { gateError, howText, momentText } from "../../../lib/gateText";
import { Button } from "../../../ui/Button";
import { Select } from "../../../ui/Select";
import { StatusPill } from "../../../ui/StatusPill";
import { TextArea } from "../../../ui/TextArea";

const MOMENTS: Phase[] = ["reply", "message", "after"];

/** 「試試看」 for text: paste a text and see what the rules of a moment make of it, without sending anything. */
export function TryText({ bot }: { bot: number }) {
  useT();
  const [phase, setPhase] = useState<Phase>("reply");
  const [text, setText] = useState("");
  const [got, setGot] = useState<TriedText | null>(null);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);

  async function go() {
    setBusy(true);
    setError("");
    try {
      setGot(await gateApi.tryText(bot, phase, text));
    } catch (e) {
      setGot(null);
      setError(gateError(e instanceof Error ? e.message : ""));
    }
    setBusy(false);
  }

  const touched = got && (got.hits.length > 0 || got.errors.length > 0);
  return (
    <section className="gate-try" aria-label={t("gate.text.tryTitle")}>
      <h3 className="gate-try-title">{t("gate.text.tryTitle")}</h3>
      <p className="sub">{t("gate.text.tryLabel")}</p>
      <div className="gate-try-form">
        <Select
          label={t("gate.text.moment_label")}
          value={phase}
          options={MOMENTS.map((m) => ({ value: m, label: momentText(m) }))}
          onChange={(m) => {
            setPhase(m);
            setGot(null);
          }}
        />
        <TextArea
          aria-label={t("gate.text.tryLabel")}
          rows={3}
          value={text}
          onChange={(e) => setText(e.target.value)}
        />
        <Button
          variant="primary"
          disabled={busy || !text.trim()}
          onClick={() => void go()}
        >
          {t("gate.text.tryRun")}
        </Button>
      </div>
      {error ? <p className="msg bad">{error}</p> : null}
      {got ? (
        <div className="gate-try-result" aria-live="polite">
          {touched ? null : <p className="sub">{t("gate.text.tryNothing")}</p>}
          {got.hits
            .filter((h) => h.how === "fix")
            .map((h) => (
              <p key={h.rule}>
                <StatusPill status="ok">{howText("fix")}</StatusPill> {h.from} →{" "}
                {h.to}
              </p>
            ))}
          {got.retry ? <p>{t("gate.text.tryRetry")}</p> : null}
          {got.ask ? <p>{t("gate.text.tryAsk")}</p> : null}
          {got.flags.length > 0 ? <p>{t("gate.text.tryFlag")}</p> : null}
          {got.errors.map((e) => (
            <p key={e.rule} className="msg bad">
              {t("gate.text.tryError", { rule: String(e.rule) })}
            </p>
          ))}
          <p>
            <span className="sub">{t("gate.text.tryResult")}</span>
            <br />
            <span className="gate-try-text">{got.text}</span>
          </p>
        </div>
      ) : null}
    </section>
  );
}
