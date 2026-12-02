import { Pencil, Terminal, Trash2, Wrench } from "lucide-react";
import type { Bot } from "../../../lib/api";
import type { Secret } from "../../../lib/secretsApi";
import { Button } from "../../../ui/Button";
import { dateText, KIND_LABEL, lastUsedText } from "./secrets";

function usedText(s: Secret, bots: Bot[]): string {
  if (s.used_by.length) return s.used_by.join("、");
  if (s.kind !== "command_key") return "還沒有用在哪裡";
  const names = bots.filter((b) => s.bots.includes(b.id)).map((b) => b.name);
  return names.length ? `Bot：${names.join("、")}` : "沒有 Bot 可以用";
}

/** One secret: name, kind, where it is used, last use and created date. */
export function SecretRow({
  s,
  bots,
  onEdit,
  onDelete,
}: {
  s: Secret;
  bots: Bot[];
  onEdit: () => void;
  onDelete: () => void;
}) {
  const Icon = s.kind === "command_key" ? Terminal : Wrench;
  return (
    <li className="secret-row">
      <Icon size={18} aria-hidden="true" />
      <div className="secret-main">
        <b>{s.name}</b>
        <span className="secret-kind">{KIND_LABEL[s.kind] ?? s.kind}</span>
        {s.env_name && <code>{s.env_name}</code>}
        <span className="sub">{s.hint}</span>
      </div>
      <dl className="secret-facts">
        <div>
          <dt>用在</dt>
          <dd>{usedText(s, bots)}</dd>
        </div>
        <div>
          <dt>最近使用</dt>
          <dd>{lastUsedText(s)}</dd>
        </div>
        <div>
          <dt>建立</dt>
          <dd>{dateText(s.created_ms)}</dd>
        </div>
      </dl>
      <div className="secret-actions">
        <Button size="sm" onClick={onEdit} aria-label={`修改 ${s.name}`}>
          <Pencil size={14} />
          修改
        </Button>
        <Button
          size="sm"
          variant="danger"
          onClick={onDelete}
          disabled={s.used_by.length > 0}
          title={s.used_by.length ? "使用中，不能刪" : undefined}
          aria-label={`刪除 ${s.name}`}
        >
          <Trash2 size={14} />
          刪除
        </Button>
      </div>
    </li>
  );
}
