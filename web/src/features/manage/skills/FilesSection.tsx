import { useEffect, useRef, useState } from "react";
import { useT } from "../../../i18n";
import { api, type SkillDetail } from "../../../lib/api";
import { Disclosure } from "../../../ui/Disclosure";
import { Section } from "../../../ui/Section";

/** The text of one file, read when it is opened. `read` fetches it. */
export function FileText({
  read,
}: {
  read: () => Promise<{ text: string | null }>;
}) {
  const tr = useT();
  const [text, setText] = useState<string | null | undefined>(undefined);
  const reading = useRef(read);
  useEffect(() => {
    reading
      .current()
      .then((f) => setText(f.text))
      .catch(() => setText(null));
  }, []);
  if (text === undefined) return null;
  return <pre className="sk-file">{text ?? tr("skills.detail.binary")}</pre>;
}

export function kb(size: number): string {
  return `${Math.max(1, Math.round(size / 1024))} KB`;
}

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
