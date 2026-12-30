import { MessageSquare } from "lucide-react";
import { useT } from "../../../i18n";
import type { Bot, SkillDetail } from "../../../lib/api";
import { ListRow } from "../../../ui/ListRow";
import { Section } from "../../../ui/Section";
import { StatusPill } from "../../../ui/StatusPill";
import { outcomeBadge } from "./quality";
import { when } from "./when";

/** The latest times a Bot used the skill; each opens that conversation. */
export function UsesSection({
  uses,
  bots,
}: {
  uses: SkillDetail["uses"];
  bots: Bot[];
}) {
  const tr = useT();
  return (
    <Section title={tr("skills.detail.uses")}>
      {uses.length === 0 ? (
        <span className="sk-caption">{tr("skills.detail.noUses")}</span>
      ) : (
        uses.map((u) => {
          const badge =
            u.outcome !== undefined ? outcomeBadge(u.outcome) : null;
          return (
            <ListRow
              key={`${u.bot_id}:${u.thread_id}:${u.used_ms}`}
              icon={MessageSquare}
              title={
                bots.find((b) => b.id === u.bot_id)?.name ?? `#${u.bot_id}`
              }
              meta={[
                when(u.used_ms),
                u.version != null &&
                  tr("skills.list.version", { n: u.version }),
              ]}
              status={
                badge ? (
                  <StatusPill status={badge.status}>{badge.label}</StatusPill>
                ) : undefined
              }
              href={`#/chat/${u.bot_id}/${u.thread_id}`}
            />
          );
        })
      )}
    </Section>
  );
}
