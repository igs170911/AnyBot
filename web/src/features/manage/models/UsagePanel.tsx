import { Gauge, RefreshCw } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import {
  ApiError,
  api,
  type PlanRow,
  type Provider,
  type Usage,
} from "../../../lib/api";
import {
  agoText,
  num,
  percentOf,
  rowReset,
  stateText,
  usedLeft,
  weekStart,
} from "./plan";

/** Older than this, opening the panel asks the agent again. */
const STALE_MS = 5 * 60_000;

/** A reading from a chat has states only; ask for the real percentages. */
const needsAsking = (u: Usage, now: number) =>
  u.plan_supported &&
  (!u.plan ||
    now - u.plan.at_ms > STALE_MS ||
    (u.plan.rows.length > 0 &&
      u.plan.rows.every((r) => r.used_percent === null)));

function Row({ r }: { r: PlanRow }) {
  const tone =
    r.severity === "critical" ? "bad" : r.severity === "warning" ? "warn" : "";
  if (r.used_percent === null) {
    return (
      <div className="plan-row state-only">
        <span className="plan-name">{r.label}</span>
        <span className="plan-state">{stateText(r)}</span>
        <span className="plan-reset">{rowReset(r)}</span>
      </div>
    );
  }
  return (
    <div className="plan-row">
      <span className="plan-name">{r.label}</span>
      <div
        className={`plan-bar ${tone}`}
        role="progressbar"
        aria-label={r.label}
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={percentOf(r.used_percent)}
      >
        <i style={{ width: `${percentOf(r.used_percent)}%` }} />
      </div>
      <span className="plan-pct">{usedLeft(r.used_percent)}</span>
      <span className="plan-reset">{rowReset(r)}</span>
    </div>
  );
}

function Week({ u }: { u: Usage }) {
  return (
    <div className="week">
      <h4>AnyBot 這週記到的</h4>
      {u.week.length === 0 ? (
        <p className="plan-empty">這週還沒有用到</p>
      ) : (
        <table>
          <thead>
            <tr>
              <th>模型</th>
              <th>呼叫</th>
              <th>輸入 token</th>
              <th>輸出 token</th>
            </tr>
          </thead>
          <tbody>
            {u.week.map((m) => (
              <tr key={m.model}>
                <td>{m.model}</td>
                <td>{num(m.calls)}</td>
                <td>{num(m.input)}</td>
                <td>{num(m.output)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </div>
  );
}

/** Remaining allowance (when the service can say) and this week's use. */
export function UsagePanel({ p }: { p: Provider }) {
  const [u, setU] = useState<Usage | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  const ask = useCallback(
    async (refresh: boolean) => {
      setError("");
      setBusy(refresh);
      try {
        const since = weekStart();
        setU(
          refresh
            ? await api.refreshUsage(p.id, since)
            : await api.usage(p.id, since),
        );
      } catch (e) {
        setError(e instanceof ApiError ? e.message : "查不到用量");
      }
      setBusy(false);
    },
    [p.id],
  );

  useEffect(() => {
    let live = true;
    void (async () => {
      try {
        const first = await api.usage(p.id, weekStart());
        if (!live) return;
        setU(first);
        if (needsAsking(first, Date.now())) await ask(true);
      } catch (e) {
        if (live) setError(e instanceof ApiError ? e.message : "查不到用量");
      }
    })();
    return () => {
      live = false;
    };
  }, [p.id, ask]);

  return (
    <section className="sec" aria-label="用量">
      <div className="sec-h">
        <h3>
          <Gauge size={15} />
          用量
        </h3>
        <span className="sp" />
        <span className="ago">{u?.plan && agoText(u.plan.at_ms)}</span>
        {u?.plan_supported && (
          <button
            type="button"
            className="btn sm"
            disabled={busy}
            onClick={() => void ask(true)}
          >
            <RefreshCw size={14} />
            重新整理
          </button>
        )}
      </div>
      {error && <p className="msg bad">{error}</p>}
      {u && !u.plan_supported && (
        <p className="plan-empty">這家沒有提供剩餘額度</p>
      )}
      {u?.plan_supported && !u.plan && !error && (
        <p className="plan-empty">{busy ? "查詢中…" : "還沒查過"}</p>
      )}
      {(u?.plan?.rows.length ?? 0) > 0 && (
        <div className="sbox plan">
          {u?.plan?.rows.map((r) => (
            <Row key={r.label} r={r} />
          ))}
        </div>
      )}
      {u?.plan?.text && <pre className="plan-text">{u.plan.text}</pre>}
      {u && <Week u={u} />}
    </section>
  );
}
