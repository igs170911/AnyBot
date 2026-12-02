import { KeyRound } from "lucide-react";
import { useState } from "react";
import { api, type Provider } from "../../../lib/api";
import { Button } from "../../../ui/Button";
import { saving } from "../../../ui/toastStore";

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

  async function save(change: { key?: string; clear_key?: boolean }) {
    const saved = await saving(() =>
      api.updateProvider(p.id, {
        name: p.name,
        protocol: p.protocol,
        base_url: p.base_url,
        ...change,
      }),
    );
    if (saved === undefined) return;
    setKey("");
    setEditing(false);
    await onChanged();
  }

  if (p.has_key && !editing) {
    return (
      <div className="key-row">
        <KeyRound size={15} />
        <span>金鑰</span>
        <b>已設定 ••••</b>
        <Button onClick={() => setEditing(true)}>換一把</Button>
        <Button onClick={() => save({ clear_key: true })}>清除金鑰</Button>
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
      <Button
        variant="primary"
        disabled={!key.trim()}
        onClick={() => save({ key })}
      >
        存金鑰
      </Button>
      {editing && <Button onClick={() => setEditing(false)}>取消</Button>}
    </div>
  );
}
