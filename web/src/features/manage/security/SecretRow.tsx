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
import { ListRow } from "../../../ui/ListRow";
import { RowActions } from "../../../ui/RowActions";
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
      <ListRow
        icon={Icon}
        title={s.name}
        meta={[
          kindLabel(s.kind),
          s.env_name ?? "",
          about,
          s.hint,
          `${t("security.row.usedIn")} ${usedText(s, bots)}`,
          s.last_used
            ? `${t("security.row.lastUsed")} ${lastUsedText(s)}`
            : lastUsedText(s),
          `${t("security.row.created")} ${dateText(s.created_ms)}`,
        ]}
        actions={
          <RowActions
            primary={{
              icon: Pencil,
              label: t("security.row.editName", { name: s.name }),
              onClick: onEdit,
            }}
            items={[
              {
                icon: Eye,
                label: t("security.row.revealName", { name: s.name }),
                onSelect: onReveal,
              },
              {
                icon: Trash2,
                label: t("security.row.deleteName", { name: s.name }),
                danger: true,
                disabled: s.used_by.length > 0,
                onSelect: onDelete,
              },
            ]}
          />
        }
      />
    </li>
  );
}
