import { KeyRound } from "lucide-react";
import { useState } from "react";
import { ApiError, api, type Provider } from "../../../lib/api";

/** The key of a saved service: shown as set or not, never its value. */
export function KeyRow({
  p,
  onChanged,
}: {
  p: Provider;
  onChanged: () => Promise<void>;
}) {
  const [editing, setEditing] = useState(false);
  const [key, setKey] = useState("");
  const [note, setNote] = useState("");

  async function save(change: { key?: string; clear_key?: boolean }) {
    setNote("");
    try {
      await api.updateProvider(p.id, {
        name: p.name,
        protocol: p.protocol,
        base_url: p.base_url,
        ...change,
      });
      setKey("");
      setEditing(false);
      await onChanged();
    } catch (e) {
      setNote(e instanceof ApiError ? e.message : "存不進去");
    }
  }

  if (p.has_key && !editing) {
    return (
      <div className="key-row">
        <KeyRound size={15} />
        <span>金鑰</span>
        <b>已設定 ••••</b>
        <button type="button" className="btn" onClick={() => setEditing(true)}>
          換一把
        </button>
        <button
          type="button"
          className="btn"
          onClick={() => save({ clear_key: true })}
        >
          清除金鑰
        </button>
        {note && <span className="msg bad">{note}</span>}
      </div>
    );
  }
  return (
    <div className="key-row">
      <KeyRound size={15} />
      <label>
        <span>金鑰</span>
        <input
          type="password"
          autoComplete="off"
          value={key}
          placeholder="貼上新的金鑰"
          onChange={(e) => setKey(e.target.value)}
        />
      </label>
      <button
        type="button"
        className="btn primary"
        disabled={!key.trim()}
        onClick={() => save({ key })}
      >
        存金鑰
      </button>
      {editing && (
        <button type="button" className="btn" onClick={() => setEditing(false)}>
          取消
        </button>
      )}
      {note && <span className="msg bad">{note}</span>}
    </div>
  );
}
