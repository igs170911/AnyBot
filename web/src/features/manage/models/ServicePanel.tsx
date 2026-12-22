import { Cloud, Cpu } from "lucide-react";
import { useState } from "react";
import { t, useT } from "../../../i18n";
import { ApiError, api, type Provider } from "../../../lib/api";
import { codedText } from "../../../lib/codedText";
import { sendsTo } from "../../../lib/destination";
import { KeyRow } from "./KeyRow";
import { PricePanel } from "./PricePanel";
import { TestCard } from "./TestCard";
import { TryAsk } from "./TryAsk";
import { UsagePanel } from "./UsagePanel";

export function ServicePanel({
  p,
  onChanged,
  note,
  setNote,
}: {
  p: Provider;
  onChanged: () => Promise<void>;
  note: string;
  setNote: (m: string) => void;
}) {
  useT();
  const [fresh, setFresh] = useState(false);
  const [busy, setBusy] = useState(false);
  const [model, setModel] = useState(p.models[0] ?? "");
  // the chosen or typed name, or the first of a list that arrived since
  const picked = p.models.includes(model) ? model : (p.models[0] ?? model);

  async function retest() {
    setNote("");
    setBusy(true);
    try {
      if (p.mode === "agent") {
        const a = await api.testAgent(p.id);
        if (a.state !== "ok") setNote(a.message);
      } else {
        const r = await api.testProvider(p.id);
        if (!r.ok) setNote(codedText(r.error.message));
      }
      setFresh(true);
    } catch (e) {
      setNote(e instanceof ApiError ? e.message : t("models.testFailed"));
    }
    await onChanged();
    setBusy(false);
  }

  const Where = p.locality === "cloud" ? Cloud : Cpu;
  return (
    <div className="service-panel">
      <p className="meta sends-to">
        <Where size={16} />
        {sendsTo(p)}
      </p>
      <TestCard
        p={p}
        note={note}
        fresh={fresh}
        busy={busy}
        model={picked}
        onPick={setModel}
        onRetest={retest}
      />
      {p.mode === "api" && <KeyRow p={p} onChanged={onChanged} />}
      <TryAsk p={p} model={picked} onModel={setModel} />
      <UsagePanel p={p} />
      <PricePanel p={p} />
    </div>
  );
}
