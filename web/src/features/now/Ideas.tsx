import {
  CalendarSync,
  Eye,
  Lightbulb,
  type LucideIcon,
  Mail,
  MapPinned,
  Scale,
} from "lucide-react";
import { type Key, useT } from "../../i18n";
import { type FillIn, fillIn } from "../../lib/fillIn";
import { RowButton } from "../../ui/RowButton";
import { Section } from "../../ui/Section";

const IDEAS: { id: string; icon: LucideIcon }[] = [
  { id: "compare", icon: Scale },
  { id: "daily", icon: CalendarSync },
  { id: "plan", icon: MapPinned },
  { id: "learn", icon: Lightbulb },
  { id: "write", icon: Mail },
  { id: "watch", icon: Eye },
];

/** What one can ask for, while there is nothing else on the page: a press puts the example in the box, its subject ready to type over. */
export function Ideas({ pick }: { pick: (idea: FillIn) => void }) {
  const t = useT();
  return (
    <Section look="list" title={t("now.ideas")}>
      <div className="now-ideas">
        {IDEAS.map(({ id, icon: Icon }) => {
          const idea = fillIn(t(`now.idea.${id}` as Key));
          return (
            <RowButton key={id} className="now-idea" onClick={() => pick(idea)}>
              <Icon size={20} aria-hidden="true" />
              <span>
                <b>{t(`now.idea.${id}Title` as Key)}</b>
                <span>{idea.label}</span>
              </span>
            </RowButton>
          );
        })}
      </div>
    </Section>
  );
}
