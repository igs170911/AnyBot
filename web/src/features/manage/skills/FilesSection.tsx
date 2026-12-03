import { useT } from "../../../i18n";
import { api, type SkillDetail } from "../../../lib/api";
import { Disclosure } from "../../../ui/Disclosure";
import { Section } from "../../../ui/Section";
import { FileText, kb } from "../../../ui/SkillFiles";

/** The files that come with the skill (besides SKILL.md); open one to read it. */
export function FilesSection({
  id,
  files,
}: {
  id: number;
  files: SkillDetail["files"];
}) {
  const tr = useT();
  const others = files.filter((f) => f.path !== "SKILL.md");
  return (
    <Section title={tr("skills.detail.files")}>
      {others.length === 0 ? (
        <span className="sk-caption">{tr("skills.detail.noFiles")}</span>
      ) : (
        <ul className="sk-files">
          {others.map((f) => (
            <li key={f.path}>
              <Disclosure title={`${f.path} · ${kb(f.size)}`}>
                <FileText read={() => api.skillFile(id, f.path)} />
              </Disclosure>
            </li>
          ))}
        </ul>
      )}
    </Section>
  );
}
