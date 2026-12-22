import { GitCompare } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { t, useT } from "../../../i18n";
import { api, type FileChange, type SkillDetail } from "../../../lib/api";
import { Dialog } from "../../../ui/Dialog";
import { ErrorNote } from "../../../ui/ErrorNote";
import { ListRow } from "../../../ui/ListRow";
import { RowActions } from "../../../ui/RowActions";
import { Section } from "../../../ui/Section";
import { ChangeList } from "../../../ui/SkillFiles";
import { Tag } from "../../../ui/Tag";
import { reasonOf, saving } from "../../../ui/toastStore";
import { noteOf, when } from "./when";

function noteText(note: string): string | undefined {
  const n = noteOf(note);
  if (!n) return undefined;
  return n.key === "restore"
    ? t("skills.note.restore", { n: n.n })
    : t(`skills.note.${n.key}`);
}

/** What changed from `version` to the current one, with 「還原到第 N 版」 as the answer. */
function DiffDialog({
  id,
  version,
  current,
  close,
  restored,
}: {
  id: number;
  version: number;
  current: number;
  close: () => void;
  restored: () => void;
}) {
  const tr = useT();
  const [changes, setChanges] = useState<FileChange[] | null>(null);
  const [error, setError] = useState("");
  const load = useCallback(() => {
    setError("");
    api
      .skillDiff(id, version, current)
      .then(setChanges)
      .catch((e: unknown) => setError(reasonOf(e)));
  }, [id, version, current]);
  useEffect(load, [load]);
  const restore = async () => {
    close();
    if (
      await saving(
        () => api.restoreSkill(id, version),
        tr("skills.detail.restored", { n: version }),
      )
    )
      restored();
  };
  return (
    <Dialog
      title={tr("skills.detail.diffTitle", { from: version, to: current })}
      onClose={close}
      confirm={{
        label: tr("skills.detail.restoreTo", { n: version }),
        onClick: () => void restore(),
      }}
    >
      {changes ? <ChangeList changes={changes} /> : null}
      {error ? <ErrorNote text={error} retry={load} /> : null}
    </Dialog>
  );
}

/** Every saved version, newest first; an older one shows what changed and can be brought back (FR-skill-4, FR-skill-22). */
export function VersionsSection({
  d,
  onChanged,
}: {
  d: SkillDetail;
  onChanged: () => void;
}) {
  const tr = useT();
  const [look, setLook] = useState<number | null>(null);
  const current = d.skill.version;
  return (
    <Section title={tr("skills.detail.versions")}>
      {d.versions.map((v) => (
        <ListRow
          key={v.version}
          title={tr("skills.list.version", { n: v.version })}
          meta={[when(v.created_ms), noteText(v.note)]}
          status={
            v.version === current ? (
              <Tag>{tr("skills.detail.current")}</Tag>
            ) : undefined
          }
          actions={
            v.version === current ? undefined : (
              <RowActions
                primary={{
                  icon: GitCompare,
                  label: tr("skills.detail.diff"),
                  onClick: () => setLook(v.version),
                }}
              />
            )
          }
        />
      ))}
      {look !== null ? (
        <DiffDialog
          id={d.skill.id}
          version={look}
          current={current}
          close={() => setLook(null)}
          restored={onChanged}
        />
      ) : null}
    </Section>
  );
}
