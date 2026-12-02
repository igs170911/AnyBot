import { RefreshCw, Trash2 } from "lucide-react";
import { useState } from "react";
import { ApiError, api, type Provider } from "../../../lib/api";
import { sendsTo } from "../../../lib/destination";
import { KeyRow } from "./KeyRow";
import { TryAsk } from "./TryAsk";
import { UsagePanel } from "./UsagePanel";

export function ServicePanel({
  p,
  onChanged,
}: {
  p: Provider;
  onChanged: () => Promise<void>;
}) {
  const [note, setNote] = useState("");

  async function retest() {
    setNote("");
    try {
      if (p.mode === "agent") {
        const a = await api.testAgent(p.id);
        if (a.state !== "ok") setNote(a.message);
      } else {
        const r = await api.testProvider(p.id);
        if (!r.ok) setNote(r.error.message);
      }
    } catch (e) {
      setNote(e instanceof ApiError ? e.message : "測試失敗");
    }
    await onChanged();
  }

  async function remove() {
    if (!window.confirm(`刪除「${p.name}」？`)) return;
    try {
      await api.deleteProvider(p.id);
      await onChanged();
    } catch (e) {
      setNote(e instanceof ApiError ? e.message : "刪不掉");
    }
  }

  return (
    <div className="service-panel">
      <p className="meta sends-to">{sendsTo(p)}</p>
      <div className="panel-actions">
        <button type="button" className="btn" onClick={retest}>
          <RefreshCw size={15} />
          重新測試
        </button>
        <button type="button" className="btn" onClick={remove}>
          <Trash2 size={15} />
          刪除
        </button>
      </div>
      {(note || p.test_message) && (
        <p className="msg bad test-why">{note || p.test_message}</p>
      )}
      <UsagePanel p={p} />
      {p.mode === "api" && <KeyRow p={p} onChanged={onChanged} />}
      <TryAsk p={p} />
    </div>
  );
}
