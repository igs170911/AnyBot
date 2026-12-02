import {
  Contact,
  CreditCard,
  Eye,
  Globe,
  Pencil,
  Terminal,
  Trash2,
  Wrench,
} from "lucide-react";
import { t, useT } from "../../../i18n";
import type { Bot } from "../../../lib/api";
import { codedText } from "../../../lib/codedText";
import type { Secret, SecretKind } from "../../../lib/secretsApi";
import { Button } from "../../../ui/Button";
import { brandLabel } from "./fields";
import { dateText, kindLabel, lastUsedText } from "./secrets";

const ICONS = {
  command_key: Terminal,
  service_key: Wrench,
  login: Globe,
  card: CreditCard,
  contact: Contact,
} satisfies Record<SecretKind, unknown>;

/** What a list may say about a secret besides its name: site and user, or card and last four. */
function summary(s: Secret): string {
  const m = s.meta;
  if (s.kind === "card" && m.last4)
    return [`${brandLabel(m.brand)} •••• ${m.last4}`, m.expiry]
      .filter(Boolean)
      .join(t("security.join"));
  if (s.kind === "login")
    return [m.username, ...(m.sites ?? [])]
      .filter(Boolean)
      .join(t("security.join"));
  return "";
}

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
  onReveal,
  onDelete,
}: {
  s: Secret;
  bots: Bot[];
  onEdit: () => void;
  onReveal: () => void;
  onDelete: () => void;
}) {
  useT();
  const Icon = ICONS[s.kind];
  const about = summary(s);
  return (
    <li className="secret-row">
      <Icon size={18} aria-hidden="true" />
      <div className="secret-main">
        <b>{s.name}</b>
        <span className="secret-kind">{kindLabel(s.kind)}</span>
        {s.env_name && <code>{s.env_name}</code>}
        {about && <span className="secret-about">{about}</span>}
        <span className="secret-dots" aria-hidden="true">
          ••••••••
        </span>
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
          onClick={onReveal}
          aria-label={t("security.row.revealName", { name: s.name })}
        >
          <Eye size={14} />
          {t("security.row.reveal")}
        </Button>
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
