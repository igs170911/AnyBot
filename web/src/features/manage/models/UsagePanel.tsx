import { Gauge, RefreshCw } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { t, useT } from "../../../i18n";
import {
  ApiError,
  api,
  type PlanRow,
  type Provider,
  type Usage,
} from "../../../lib/api";
import { codedText } from "../../../lib/codedText";
import { Button } from "../../../ui/Button";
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
        <span className="plan-name">{codedText(r.label)}</span>
        <span className="plan-state">{stateText(r)}</span>
        <span className="plan-reset">{rowReset(r)}</span>
      </div>
    );
  }
  return (
    <div className="plan-row">
      <span className="plan-name">{codedText(r.label)}</span>
      <div
        className={`plan-bar ${tone}`}
        role="progressbar"
        aria-label={codedText(r.label)}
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
  useT();
  return (
    <div className="week">
      <h4>{t("models.usage.week")}</h4>
      {u.week.length === 0 ? (
        <p className="plan-empty">{t("models.usage.weekEmpty")}</p>
      ) : (
        <table>
          <thead>
            <tr>
              <th>{t("models.usage.model")}</th>
              <th>{t("models.usage.calls")}</th>
              <th>{t("models.usage.input")}</th>
              <th>{t("models.usage.output")}</th>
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
  useT();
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
        setError(e instanceof ApiError ? e.message : t("models.usage.failed"));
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
        if (live)
          setError(
            e instanceof ApiError ? e.message : t("models.usage.failed"),
          );
      }
    })();
    return () => {
      live = false;
    };
  }, [p.id, ask]);

  return (
    <section className="sec" aria-label={t("models.usage.title")}>
      <div className="sec-h">
        <h3>
          <Gauge size={15} />
          {t("models.usage.title")}
        </h3>
        <span className="sp" />
        <span className="ago">{u?.plan && agoText(u.plan.at_ms)}</span>
        {u?.plan_supported && (
          <Button size="sm" disabled={busy} onClick={() => void ask(true)}>
            <RefreshCw size={14} />
            {t("models.usage.refresh")}
          </Button>
        )}
      </div>
      {error && <p className="msg bad">{error}</p>}
      {u && !u.plan_supported && (
        <p className="plan-empty">{t("models.usage.unsupported")}</p>
      )}
      {u?.plan_supported && !u.plan && !error && (
        <p className="plan-empty">
          {busy ? t("models.usage.checking") : t("models.usage.never")}
        </p>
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
