import { useT } from "../../../i18n";
import { api, type SkillDetail } from "../../../lib/api";
import { Button } from "../../../ui/Button";
import { FieldRow } from "../../../ui/FieldRow";
import { Section } from "../../../ui/Section";
import { Tag } from "../../../ui/Tag";
import { saving } from "../../../ui/toastStore";

/**
 * 「信任腳本」 makes one allow rule set for every Bot, only for this skill's
 * folder (FR-skill-16); the commands of `allowed-tools` become rules only when
 * asked (FR-skill-17). A new version with more scripts shows fewer trusted.
 */
export function TrustSection({
  d,
  onChanged,
}: {
  d: SkillDetail;
  onChanged: () => void;
}) {
  const tr = useT();
  const id = d.skill.id;
  const total = d.trust?.total ?? 0;
  const done = d.trust?.trusted ?? 0;
  const run = async (go: () => Promise<unknown>) => {
    if ((await saving(go)) !== undefined) onChanged();
  };
  if (total === 0 && d.tools.length === 0)
    return (
      <Section title={tr("skills.trust.title")}>
        <span className="sk-caption">{tr("skills.trust.none")}</span>
      </Section>
    );
  return (
    <Section title={tr("skills.trust.title")}>
      {total > 0 ? (
        <FieldRow label={tr("skills.trust.scripts", { n: total })}>
          {done === total ? (
            <Tag>{tr("skills.trust.state", { done, total })}</Tag>
          ) : (
            <>
              <span className="sk-caption">
                {done > 0
                  ? tr("skills.trust.again", { n: total - done })
                  : tr("skills.trust.hint")}
              </span>
              <Button onClick={() => void run(() => api.trustSkillScripts(id))}>
                {tr("skills.trust.button")}
              </Button>
            </>
          )}
        </FieldRow>
      ) : null}
      {d.tools.length > 0 ? (
        <FieldRow label={tr("skills.trust.tools")}>
          <div className="sk-stack">
            <code>{d.tools.join(tr("common.comma"))}</code>
            <span className="sk-caption">{tr("skills.trust.toolsHint")}</span>
          </div>
          <Button onClick={() => void run(() => api.addSkillToolRules(id))}>
            {tr("skills.trust.addRules")}
          </Button>
        </FieldRow>
      ) : null}
    </Section>
  );
}
