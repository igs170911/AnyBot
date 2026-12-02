import { Check, CircleAlert, CircleCheck, RefreshCw } from "lucide-react";
import { t, useT } from "../../../i18n";
import type { Provider } from "../../../lib/api";
import { codedText } from "../../../lib/codedText";
import { Button } from "../../../ui/Button";
import { statusOf } from "./status";

function aboutLevel(level: Provider["level"]): string {
  if (level === "A") return t("models.test.viaAll");
  if (level === "B") return t("models.test.viaTools");
  return t("models.test.chatOnly");
}

/** The 測試 section: what the last test found, and the models to pick from. */
export function TestCard({
  p,
  note,
  fresh,
  busy,
  model,
  onPick,
  onRetest,
}: {
  p: Provider;
  note: string;
  fresh: boolean;
  busy: boolean;
  model: string;
  onPick: (m: string) => void;
  onRetest: () => void;
}) {
  useT();
  const st = statusOf(p);
  const tested =
    p.mode === "agent" ? p.test_state !== null : p.last_test_ok !== null;
  const ok = st.tone === "ok";
  const why = note || (!ok && tested ? codedText(p.test_message) : "");
  return (
    <section className="sec" aria-label={t("models.test.title")}>
      <div className="sec-h">
        <h3>{t("models.test.title")}</h3>
        <span className="sp" />
        {fresh && <span className="ago">{t("models.test.justNow")}</span>}
        <Button size="sm" disabled={busy} onClick={onRetest}>
          <RefreshCw size={14} />
          {t("models.test.retest")}
        </Button>
      </div>
      <div className="sbox">
        {tested ? (
          <div className="teststat">
            <span className={ok ? "ic" : "ic bad"}>
              {ok ? <CircleCheck size={20} /> : <CircleAlert size={20} />}
            </span>
            <div>
              <b>
                {st.text}
                {ok &&
                  p.mode === "agent" &&
                  t("models.test.level", { level: p.level ?? "C" })}
              </b>
              <div className={ok ? "ds" : "ds test-why"}>
                {ok
                  ? t("models.test.replied", {
                      name: p.name,
                      n: p.model_count,
                    }) + (p.mode === "agent" ? aboutLevel(p.level) : "")
                  : why}
              </div>
            </div>
          </div>
        ) : (
          <div className="ds">{t("models.test.untested")}</div>
        )}
        {p.models.length > 0 && (
          <>
            <div className="chips-h">
              {t("models.test.models")} <span>{t("models.test.pickHint")}</span>
            </div>
            <div className="chips">
              {p.models.map((m) => (
                <button
                  type="button"
                  key={m}
                  className={m === model ? "chip on" : "chip"}
                  aria-pressed={m === model}
                  onClick={() => onPick(m)}
                >
                  {m === model && <Check size={13} />}
                  {m}
                  {m === model && (
                    <small className="cur">{t("models.test.current")}</small>
                  )}
                </button>
              ))}
            </div>
          </>
        )}
      </div>
    </section>
  );
}
