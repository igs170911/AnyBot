import { ArrowRight } from "lucide-react";
import { useState } from "react";
import { BotFace } from "../../avatar/BotFace";
import { ApiError, api, type Bot } from "../../lib/api";
import { Button } from "../../ui/Button";
import { canCreateGroup } from "./newState";

/** The group tab: a name and the member Bots; 「開始聊天」 makes the group and opens its chat. */
export function NewGroupTab({
  bots,
  close,
  created,
}: {
  bots: Bot[];
  close: () => void;
  created: (id: number) => void;
}) {
  const [name, setName] = useState("");
  const [members, setMembers] = useState<number[]>([]);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const list = bots.filter((b) => b.kind === "bot");

  const toggle = (id: number) =>
    setMembers((m) =>
      m.includes(id) ? m.filter((x) => x !== id) : [...m, id],
    );

  async function start() {
    setBusy(true);
    setError("");
    try {
      const chat = await api.createGroupChat(name.trim() || undefined, members);
      created(chat.id);
    } catch (e) {
      setError(e instanceof ApiError ? e.message : "建不起來");
      setBusy(false);
    }
  }

  return (
    <>
      <label className="new-field">
        <span>名字</span>
        <input
          aria-label="群組名字"
          value={name}
          maxLength={60}
          placeholder="群組聊天"
          onChange={(e) => setName(e.target.value)}
        />
      </label>
      <fieldset className="new-members">
        <legend>成員（至少選兩個 Bot）</legend>
        {list.length === 0 ? <p className="sub">還沒有 Bot</p> : null}
        {list.map((b) => (
          <label key={b.id} className={members.includes(b.id) ? "on" : ""}>
            <input
              type="checkbox"
              checked={members.includes(b.id)}
              onChange={() => toggle(b.id)}
            />
            <BotFace face={b.face} scale={1.5} />
            <span>{b.name}</span>
          </label>
        ))}
      </fieldset>
      {error ? <p className="msg bad new-error">{error}</p> : null}
      <div className="new-foot">
        <span className="sub">成員的發言順序就是勾選的順序</span>
        <Button onClick={close}>取消</Button>
        <Button
          variant="primary"
          disabled={busy || !canCreateGroup(members)}
          onClick={() => void start()}
        >
          開始聊天
          <ArrowRight size={15} />
        </Button>
      </div>
    </>
  );
}
