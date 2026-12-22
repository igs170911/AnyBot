import { useEffect, useState } from "react";
import { t, useT } from "../i18n";
import { api, type InstallCard } from "../lib/api";
import { Dialog } from "./Dialog";
import { Disclosure } from "./Disclosure";
import { ChangeList, FileText, kb } from "./SkillFiles";
import { Tag } from "./Tag";
import { TextArea } from "./TextArea";
import { reasonOf, toast } from "./toastStore";
import "./skillConfirm.css";

/** What an install did, for the caller to go on with. */
export type Installed = {
  id: number;
  name: string;
  version: number;
  updated: boolean;
};

/** SKILL.md as the waiting skill has it, to be changed before it is kept. */
function MdEdit({
  id,
  text,
  setText,
}: {
  id: number;
  text: string | null;
  setText: (v: string) => void;
}) {
  const tr = useT();
  useEffect(() => {
    api
      .pendingSkillFile(id, "SKILL.md")
      .then((f) => setText(f.text ?? ""))
      .catch(() => undefined);
  }, [id, setText]);
  return (
    <TextArea
      className="sk-md"
      aria-label={tr("skills.card.mdLabel")}
      value={text ?? ""}
      spellCheck={false}
      onChange={(e) => setText(e.target.value)}
    />
  );
}

/**
 * The card every way of bringing in a skill ends in (FR-skill-6, NFR-skill-5):
 * the name, what it says, its files (scripts open to read), which Bots would
 * know it, and for the same name which versions and what differs. Nothing is
 * kept until the confirm button; closing the card throws the waiting skill
 * away. With `editable` (a Bot's own draft in the chat) SKILL.md can be
 * changed first (FR-skill-18).
 */
export function SkillConfirm({
  card,
  close,
  installed,
  editable = false,
}: {
  card: InstallCard;
  close: () => void;
  installed: (done: Installed) => void;
  editable?: boolean;
}) {
  const tr = useT();
  const [busy, setBusy] = useState(false);
  const [md, setMd] = useState<string | null>(null);
  const [first, setFirst] = useState<string | null>(null);
  const update = card.update;

  const cancel = () => {
    close();
    api.cancelSkill(card.id).catch(() => undefined);
  };
  const install = async () => {
    if (busy) return;
    setBusy(true);
    try {
      let id = card.id;
      if (editable && md !== null && first !== null && md !== first)
        id = (await api.editPendingSkillMd(card.id, md)).id;
      const done = await api.installSkill(id);
      close();
      toast.undoable(
        done.updated
          ? t("skills.card.updated", { name: done.name, n: done.version })
          : t("skills.card.installed", { name: done.name }),
        () => {
          const undo = update
            ? api.restoreSkill(done.id, update.from)
            : api.deleteSkill(done.id);
          undo.catch((e: unknown) => toast.failed(reasonOf(e)));
        },
      );
      installed(done);
    } catch (e) {
      setBusy(false);
      toast.failed(reasonOf(e));
    }
  };
  // the text as it came, to tell whether it was changed
  const setText = (v: string) => {
    setMd(v);
    setFirst((f) => f ?? v);
  };
  return (
    <Dialog
      title={
        update
          ? tr("skills.card.titleUpdate", { name: card.name })
          : tr("skills.card.titleNew", { name: card.name })
      }
      label={card.name}
      onClose={cancel}
      confirm={{
        label: update ? tr("skills.card.update") : tr("skills.card.install"),
        disabled: busy,
        onClick: () => void install(),
      }}
    >
      <div className="sk-stack">
        <p>{card.description}</p>
        {update ? (
          <p className="sk-caption">
            {tr("skills.card.versions", { from: update.from, to: update.to })}
          </p>
        ) : null}
        <p className="sk-caption">
          {card.bots.length > 0
            ? tr("skills.card.bots", {
                names: card.bots.map((b) => b.name).join(tr("common.comma")),
              })
            : tr("skills.card.noBots")}
        </p>
        <Disclosure title={tr("skills.card.files", { n: card.files.length })}>
          <ul className="sk-files">
            {card.files.map((f) => (
              <li key={f.path}>
                {f.script ? (
                  <Disclosure title={`${f.path} · ${kb(f.size)}`}>
                    <FileText
                      read={() => api.pendingSkillFile(card.id, f.path)}
                    />
                  </Disclosure>
                ) : (
                  <span>
                    <code>{f.path}</code> <Tag>{kb(f.size)}</Tag>
                  </span>
                )}
              </li>
            ))}
          </ul>
        </Disclosure>
        {card.scripts > 0 ? (
          <p className="sk-caption">
            {tr("skills.card.scripts", { n: card.scripts })}
          </p>
        ) : null}
        {editable ? (
          <Disclosure title={tr("skills.card.edit")}>
            <MdEdit id={card.id} text={md} setText={setText} />
          </Disclosure>
        ) : null}
        {update ? (
          <Disclosure title={tr("skills.card.changes")} defaultOpen>
            <ChangeList changes={update.changes} />
          </Disclosure>
        ) : null}
      </div>
    </Dialog>
  );
}
