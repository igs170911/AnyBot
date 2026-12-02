import { Gauge } from "lucide-react";
import type { Provider } from "../../../lib/api";
import { PLAN_ROWS, percentOf, resetText } from "./plan";

/** How much of the subscription's allowance is used, from the last chat. */
export function PlanUsage({ p }: { p: Provider }) {
  const rows = PLAN_ROWS.filter(([kind]) => p.plan?.[kind]);
  return (
    <section className="plan" aria-label="方案用量">
      <h3>
        <Gauge size={15} />
        方案用量
      </h3>
      {rows.length === 0 && <p className="plan-empty">聊過一次之後就會顯示</p>}
      {rows.map(([kind, label]) => {
        const l = p.plan?.[kind];
        if (!l) return null;
        const pct = percentOf(l);
        const rejected = l.status === "rejected";
        const tone = rejected
          ? "bad"
          : l.status === "allowed_warning"
            ? "warn"
            : "";
        return (
          <div className="plan-row" key={kind}>
            <span className="plan-name">{label}</span>
            <div
              className={`plan-bar ${tone}`}
              role="progressbar"
              aria-label={label}
              aria-valuemin={0}
              aria-valuemax={100}
              aria-valuenow={pct}
            >
              <i style={{ width: `${pct}%` }} />
            </div>
            <span className="plan-pct">{pct}%</span>
            <span className="plan-reset">
              {rejected && <b className="bad">已達上限 · </b>}
              {l.resets_at_ms !== null && resetText(l.resets_at_ms)}
            </span>
          </div>
        );
      })}
    </section>
  );
}
