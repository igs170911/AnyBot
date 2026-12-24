import { BarChart3 } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { useT } from "../../i18n";
import { activityApi, type Usage } from "../../lib/activityApi";
import {
  cacheHitRate,
  cacheHitText,
  dayLabel,
  groupDays,
  rangeOf,
  tokensText,
  toolsOf,
  totalInput,
  tzMinutes,
  usd,
} from "../../lib/activityState";
import { ApiError, type Bot } from "../../lib/api";
import { onServerEvent } from "../../lib/eventStream";
import { toolName } from "../../lib/toolName";
import { EmptyState } from "../../ui/EmptyState";
import { ErrorNote } from "../../ui/ErrorNote";
import { Section } from "../../ui/Section";
import { Segmented } from "../../ui/Segmented";

type Span = "today" | "week" | "month";

/** Tokens and cost per Bot per day, and how often each tool was used. */
export function UsageTab({ bots }: { bots: Bot[] }) {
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
  const name = (id: number) =>
    id === 0
      ? t("tasks.usage.noBot")
      : (bots.find((b) => b.id === id)?.name ?? `#${id}`);
  // the days are the person's own, counted from the same start as the server's
  const at = Date.now();
  const today = Math.floor((at + tzMinutes(at) * 60_000) / 86_400_000);
  const dayName = (day: number) =>
    day === today
      ? t("tasks.usage.today")
      : day === today - 1
        ? t("shell.ago.yesterday")
        : dayLabel(day);
  const days = groupDays(usage?.days ?? []);
  const sum = (f: (d: (typeof days)[number]) => number) =>
    days.reduce((n, d) => n + f(d), 0);
  const totals = {
    input: sum((d) => d.input),
    cache_read: sum((d) => d.cache_read),
    cache_write: sum((d) => d.cache_write),
  };
  const totalRate = cacheHitRate(totals);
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
      {error ? <ErrorNote text={error} retry={() => void load()} /> : null}
      <section className="us-totals" aria-label={t("tasks.usage.total")}>
        <div className="pg-box">
          <span className="sub">{t("tasks.usage.input")}</span>
          <b data-testid="us-input">{tokensText(totalInput(totals))}</b>
        </div>
        <div className="pg-box">
          <span className="sub">{t("tasks.usage.cacheHit")}</span>
          <b data-testid="us-cache">
            {totalRate === null ? t("tasks.usage.cacheNone") : `${totalRate}%`}
          </b>
          {totals.cache_read > 0 ? (
            <span className="sub us-cache-sub" data-testid="us-cache-read">
              {t("tasks.usage.cacheRead", { n: tokensText(totals.cache_read) })}
            </span>
          ) : null}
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
        <EmptyState icon={BarChart3} text={t("tasks.usage.empty")} />
      ) : null}
      {days.map((d) => {
        const dayRate = cacheHitRate(d);
        const cacheHint =
          d.cache_read > 0 && dayRate !== null
            ? ` · ${t("tasks.usage.cacheHit")} ${dayRate}%`
            : "";
        return (
          <Section
            key={d.day}
            title={dayName(d.day)}
            hint={`${t("tasks.usage.tokens", { n: tokensText(totalInput(d) + d.output) })}${cacheHint} · ${usd(d.cost)}`}
          >
            <div className="us-table-wrap">
              <table className="us-table">
                <thead>
                  <tr>
                    <th>{t("tasks.usage.bot")}</th>
                    <th>{t("tasks.usage.calls")}</th>
                    <th>{t("tasks.usage.input")}</th>
                    <th>{t("tasks.usage.cacheHit")}</th>
                    <th>{t("tasks.usage.output")}</th>
                    <th>{t("tasks.usage.cost")}</th>
                  </tr>
                </thead>
                <tbody>
                  {d.rows.map((r) => (
                    <tr key={r.bot_id}>
                      <td>{name(r.bot_id)}</td>
                      <td>{r.calls}</td>
                      <td>{tokensText(totalInput(r))}</td>
                      <td>{cacheHitText(r)}</td>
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
            </div>
          </Section>
        );
      })}
      {botIds.length > 0 ? (
        <Section title={t("tasks.usage.tools")}>
          <ul className="us-tools">
            {botIds.map((id) => (
              <li key={id}>
                <b>{name(id)}</b>
                <span>
                  {toolsOf(usage?.tools ?? [], id)
                    .map(
                      (x) =>
                        `${x.tool === "click" ? t("tasks.usage.clicks") : toolName(x.tool)} ×${x.n}`,
                    )
                    .join("　")}
                </span>
              </li>
            ))}
          </ul>
        </Section>
      ) : null}
    </>
  );
}
