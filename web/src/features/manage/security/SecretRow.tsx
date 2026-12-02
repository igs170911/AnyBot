import { Pencil, Terminal, Trash2, Wrench } from "lucide-react";
import { t, useT } from "../../../i18n";
import type { Bot } from "../../../lib/api";
import { codedText } from "../../../lib/codedText";
import type { Secret } from "../../../lib/secretsApi";
import { Button } from "../../../ui/Button";
import { dateText, kindLabel, lastUsedText } from "./secrets";

function usedText(s: Secret, bots: Bot[]): string {
  if (s.used_by.length)
    return s.used_by.map(codedText).join(t("security.join"));
  if (s.kind !== "command_key") return t("security.row.unused");
  const names = bots.filter((b) => s.bots.includes(b.id)).map((b) => b.name);
  return names.length
    ? t("security.row.bots", { names: names.join(t("security.join")) })
    : t("security.row.noBots");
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
  useT();
  const Icon = s.kind === "command_key" ? Terminal : Wrench;
  return (
    <li className="secret-row">
      <Icon size={18} aria-hidden="true" />
      <div className="secret-main">
        <b>{s.name}</b>
        <span className="secret-kind">{kindLabel(s.kind)}</span>
        {s.env_name && <code>{s.env_name}</code>}
        <span className="sub">{s.hint}</span>
      </div>
      <dl className="secret-facts">
        <div>
          <dt>{t("security.row.usedIn")}</dt>
          <dd>{usedText(s, bots)}</dd>
        </div>
        <div>
          <dt>{t("security.row.lastUsed")}</dt>
          <dd>{lastUsedText(s)}</dd>
        </div>
        <div>
          <dt>{t("security.row.created")}</dt>
          <dd>{dateText(s.created_ms)}</dd>
        </div>
      </dl>
      <div className="secret-actions">
        <Button
          size="sm"
          onClick={onEdit}
          aria-label={t("security.row.editName", { name: s.name })}
        >
          <Pencil size={14} />
          {t("security.row.edit")}
        </Button>
        <Button
          size="sm"
          variant="danger"
          onClick={onDelete}
          disabled={s.used_by.length > 0}
          title={s.used_by.length ? t("security.row.inUse") : undefined}
          aria-label={t("security.row.deleteName", { name: s.name })}
        >
          <Trash2 size={14} />
          {t("security.row.delete")}
        </Button>
      </div>
    </li>
  );
}
