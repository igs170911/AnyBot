import { ArrowRight } from "lucide-react";
import { useState } from "react";
import { BotFace } from "../../avatar/BotFace";
import { useT } from "../../i18n";
import { ApiError, api, type Bot } from "../../lib/api";
import { Button } from "../../ui/Button";
import { RowButton } from "../../ui/RowButton";
import { TextField } from "../../ui/TextField";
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
  const t = useT();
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
      setError(e instanceof ApiError ? e.message : t("shell.new.createFailed"));
      setBusy(false);
    }
  }

  return (
    <>
      <div className="new-field">
        <span>{t("shell.new.name")}</span>
        <TextField
          aria-label={t("shell.new.groupName")}
          value={name}
          maxLength={60}
          placeholder={t("shell.addGroupChat")}
          onChange={(e) => setName(e.target.value)}
        />
      </div>
      <fieldset className="new-members">
        <legend>{t("shell.new.members")}</legend>
        {list.length === 0 ? (
          <p className="sub">{t("shell.railEmpty")}</p>
        ) : null}
        {list.map((b) => (
          <RowButton
            key={b.id}
            role="checkbox"
            aria-checked={members.includes(b.id)}
            className={`new-member${members.includes(b.id) ? " on" : ""}`}
            onClick={() => toggle(b.id)}
          >
            <BotFace face={b.face} scale={1.5} />
            <span>{b.name}</span>
          </RowButton>
        ))}
      </fieldset>
      {error ? <p className="msg bad new-error">{error}</p> : null}
      <div className="new-foot">
        <span className="sub">{t("shell.new.groupHint")}</span>
        <Button onClick={close}>{t("shell.new.cancel")}</Button>
        <Button
          variant="primary"
          disabled={busy || !canCreateGroup(members)}
          onClick={() => void start()}
        >
          {t("shell.new.start")}
          <ArrowRight size={15} />
        </Button>
      </div>
    </>
  );
}
