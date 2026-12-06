import { Search } from "lucide-react";
import { useState } from "react";
import { t, useT } from "../../i18n";
import { isEnter } from "../../lib/ime";
import {
  memoryApi,
  type ProbeResult,
  type ProbeRow,
} from "../../lib/memoryApi";
import { Button } from "../../ui/Button";
import { Disclosure } from "../../ui/Disclosure";
import { EmptyState } from "../../ui/EmptyState";
import { ErrorNote } from "../../ui/ErrorNote";
import { ListRow } from "../../ui/ListRow";
import { StatusPill } from "../../ui/StatusPill";
import { TextField } from "../../ui/TextField";

/** The score of each step of the search for one chunk, as short phrases (FR-mem-33). */
export function stepText(r: ProbeRow): string[] {
  const out = [t("memory.why.place", { n: r.place })];
  if (r.text_rank !== null) out.push(t("memory.why.text", { n: r.text_rank }));
  if (r.coverage > 0)
    out.push(t("memory.why.coverage", { n: Math.round(r.coverage * 100) }));
  if (r.vec_rank !== null)
    out.push(
      t("memory.why.meaning", { n: r.vec_rank, sim: r.similarity.toFixed(2) }),
    );
  if (r.fused > 0) out.push(t("memory.probe.fused", { n: r.fused.toFixed(2) }));
  if (r.via) out.push(t("memory.why.via", { title: r.via }));
  if (r.pinned) out.push(t("memory.why.pinned"));
  if (r.recent) out.push(t("memory.why.recent"));
  if (r.stale) out.push(t("memory.why.stale"));
  out.push(t("memory.probe.score", { n: r.score.toFixed(2) }));
  return out;
}

/**
 * 「搜尋測試台」 on the memory page: type a sentence, see the chunks it finds
 * and why, step by step — to find out why a search is off.
 */
export function Probe({ bot }: { bot?: number }) {
  useT();
  const [q, setQ] = useState("");
  const [result, setResult] = useState<ProbeResult | null>(null);
  const [failed, setFailed] = useState(false);
  const [busy, setBusy] = useState(false);
  const run = () => {
    const text = q.trim();
    if (!text) return;
    setBusy(true);
    memoryApi
      .probe(text, bot)
      .then((r) => {
        setResult(r);
        setFailed(false);
      })
      .catch(() => setFailed(true))
      .finally(() => setBusy(false));
  };
  return (
    <Disclosure title={t("memory.probe.title")}>
      <div className="mem-add" data-probe>
        <TextField
          aria-label={t("memory.probe.label")}
          placeholder={t("memory.probe.label")}
          value={q}
          onChange={(e) => setQ(e.target.value)}
          onKeyDown={(e) => isEnter(e) && run()}
        />
        <Button disabled={!q.trim() || busy} onClick={run}>
          {t("memory.probe.run")}
        </Button>
      </div>
      {failed ? (
        <ErrorNote text={t("memory.probe.failed")} retry={run} />
      ) : result === null ? null : result.rows.length === 0 ? (
        <EmptyState icon={Search} text={t("memory.probe.empty")} />
      ) : (
        <div className="mem-list">
          {result.meaning.state !== "ready" ? (
            <p className="sub">{t("memory.probe.words")}</p>
          ) : null}
          {result.rows.map((r) => (
            <ListRow
              key={r.chunk_id}
              title={
                r.heading && r.heading !== r.title
                  ? `${r.title} › ${r.heading}`
                  : r.title
              }
              meta={stepText(r)}
              status={
                r.brought ? (
                  <StatusPill status="ok">
                    {t("memory.probe.brought")}
                  </StatusPill>
                ) : undefined
              }
              href={`#/memory/${r.note_id}`}
            />
          ))}
        </div>
      )}
    </Disclosure>
  );
}
