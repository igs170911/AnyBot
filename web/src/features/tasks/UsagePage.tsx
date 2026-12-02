import { useCallback, useEffect, useState } from "react";
import { useT } from "../../i18n";
import { activityApi, type Usage } from "../../lib/activityApi";
import {
  dayLabel,
  groupDays,
  rangeOf,
  tokensText,
  toolsOf,
  tzMinutes,
  usd,
} from "../../lib/activityState";
import { ApiError, type Bot } from "../../lib/api";
import { onServerEvent } from "../../lib/eventStream";
import { Segmented } from "../../ui/Segmented";

type Span = "today" | "week" | "month";

/** Tokens and cost per Bot per day, and how often each tool was used. */
export function UsagePage({ bots }: { bots: Bot[] }) {
  const t = useT();
  const [span, setSpan] = useState<Span>("today");
  const [usage, setUsage] = useState<Usage | null>(null);
  const [error, setError] = useState("");
  const load = useCallback(async () => {
    const now = Date.now();
    const r = rangeOf(span, now);
    try {
      setUsage(await activityApi.usage(r.from, r.to, tzMinutes(now)));
      setError("");
    } catch (e) {
      setError(e instanceof ApiError ? e.message : t("tasks.loadFailed"));
    }
  }, [span, t]);
  useEffect(() => {
    void load();
  }, [load]);
  useEffect(() => {
    let timer = 0;
    const off = onServerEvent((e) => {
      if (e.kind !== "model.call" && e.kind !== "turn.ended") return;
      window.clearTimeout(timer);
      timer = window.setTimeout(() => void load(), 800);
    });
    return () => {
      off();
      window.clearTimeout(timer);
    };
  }, [load]);
  const name = (id: number) => bots.find((b) => b.id === id)?.name ?? `#${id}`;
  const days = groupDays(usage?.days ?? []);
  const sum = (f: (d: (typeof days)[number]) => number) =>
    days.reduce((n, d) => n + f(d), 0);
  const unpriced = days.some((d) => d.unpriced);
  const botIds = [...new Set((usage?.tools ?? []).map((x) => x.bot_id))];
  return (
    <>
      <Segmented<Span>
        label={t("tasks.usage.span")}
        value={span}
        onChange={setSpan}
        options={[
          { value: "today", label: t("tasks.usage.today") },
          { value: "week", label: t("tasks.usage.week") },
          { value: "month", label: t("tasks.usage.month") },
        ]}
      />
      {error ? <p className="msg bad">{error}</p> : null}
      <section className="us-totals" aria-label={t("tasks.usage.total")}>
        <div className="pg-box">
          <span className="sub">{t("tasks.usage.input")}</span>
          <b data-testid="us-input">{tokensText(sum((d) => d.input))}</b>
        </div>
        <div className="pg-box">
          <span className="sub">{t("tasks.usage.output")}</span>
          <b data-testid="us-output">{tokensText(sum((d) => d.output))}</b>
        </div>
        <div className="pg-box">
          <span className="sub">{t("tasks.usage.cost")}</span>
          <b data-testid="us-cost">{usd(sum((d) => d.cost))}</b>
        </div>
      </section>
      {unpriced ? (
        <p className="sub">
          {t("tasks.usage.unpriced")}{" "}
          <a href="#/manage/models">{t("tasks.usage.setPrice")}</a>
        </p>
      ) : null}
      {usage && days.length === 0 ? (
        <p className="pg-note">{t("tasks.usage.empty")}</p>
      ) : null}
      {days.map((d) => (
        <section
          key={d.day}
          className="pg-box us-day"
          aria-label={dayLabel(d.day)}
        >
          <h3>
            {dayLabel(d.day)}
            <span className="sub">
              {t("tasks.usage.tokens", { n: tokensText(d.input + d.output) })} ·{" "}
              {usd(d.cost)}
            </span>
          </h3>
          <table className="us-table">
            <thead>
              <tr>
                <th>{t("tasks.usage.bot")}</th>
                <th>{t("tasks.usage.calls")}</th>
                <th>{t("tasks.usage.input")}</th>
                <th>{t("tasks.usage.output")}</th>
                <th>{t("tasks.usage.cost")}</th>
              </tr>
            </thead>
            <tbody>
              {d.rows.map((r) => (
                <tr key={r.bot_id}>
                  <td>{name(r.bot_id)}</td>
                  <td>{r.calls}</td>
                  <td>{tokensText(r.input)}</td>
                  <td>{tokensText(r.output)}</td>
                  <td>
                    {r.unpriced && r.cost === 0
                      ? t("tasks.usage.noPrice")
                      : usd(r.cost)}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </section>
      ))}
      {botIds.length > 0 ? (
        <section className="pg-box" aria-label={t("tasks.usage.tools")}>
          <h3>{t("tasks.usage.tools")}</h3>
          <ul className="us-tools">
            {botIds.map((id) => (
              <li key={id}>
                <b>{name(id)}</b>
                <span>
                  {toolsOf(usage?.tools ?? [], id)
                    .map(
                      (x) =>
                        `${x.tool === "click" ? t("tasks.usage.clicks") : x.tool} ×${x.n}`,
                    )
                    .join("　")}
                </span>
              </li>
            ))}
          </ul>
        </section>
      ) : null}
    </>
  );
}
