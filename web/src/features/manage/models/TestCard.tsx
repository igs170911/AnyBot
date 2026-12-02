import { Check, CircleAlert, CircleCheck, RefreshCw } from "lucide-react";
import type { Provider } from "../../../lib/api";
import { statusOf } from "./status";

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
  const st = statusOf(p);
  const tested =
    p.mode === "agent" ? p.test_state !== null : p.last_test_ok !== null;
  const ok = st.tone === "ok";
  const why = note || (!ok && tested ? p.test_message : "");
  return (
    <section className="sec" aria-label="測試">
      <div className="sec-h">
        <h3>測試</h3>
        <span className="sp" />
        {fresh && <span className="ago">剛剛測試過</span>}
        <button
          type="button"
          className="btn sm"
          disabled={busy}
          onClick={onRetest}
        >
          <RefreshCw size={14} />
          重新測試
        </button>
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
                {ok && p.mode === "agent" && " · C 級"}
              </b>
              <div className={ok ? "ds" : "ds test-why"}>
                {ok
                  ? `${p.name} 有回話，找到 ${p.model_count} 個模型。${p.mode === "agent" ? "對話只聊天，不會動到你的檔案。" : ""}`
                  : why}
              </div>
            </div>
          </div>
        ) : (
          <div className="ds">還沒測試，按「重新測試」。</div>
        )}
        {p.models.length > 0 && (
          <>
            <div className="chips-h">
              可用的模型 <span>點一個，下面試問會用它</span>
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
                  {m === model && <small className="cur">目前</small>}
                </button>
              ))}
            </div>
          </>
        )}
      </div>
    </section>
  );
}
