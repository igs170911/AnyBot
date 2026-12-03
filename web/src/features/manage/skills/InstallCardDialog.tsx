import { useState } from "react";
import { t, useT } from "../../../i18n";
import { api, type InstallCard } from "../../../lib/api";
import { Dialog } from "../../../ui/Dialog";
import { Disclosure } from "../../../ui/Disclosure";
import { Tag } from "../../../ui/Tag";
import { reasonOf, toast } from "../../../ui/toastStore";
import { ChangeList } from "./ChangeList";
import { FileText, kb } from "./FilesSection";

/**
 * The card every way of adding a skill ends in (FR-skill-6, NFR-skill-5): the
 * name, what it says, its files (scripts open to read), which Bots would know
 * it, and for the same name which versions and what differs. Nothing is kept
 * until 「安裝」; closing the card throws the waiting skill away.
 */
export function InstallCardDialog({
  card,
  close,
  installed,
}: {
  card: InstallCard;
  close: () => void;
  installed: (id: number) => void;
}) {
  const tr = useT();
  const [busy, setBusy] = useState(false);
  const update = card.update;

  const cancel = () => {
    close();
    api.cancelSkill(card.id).catch(() => undefined);
  };
  const install = async () => {
    if (busy) return;
    setBusy(true);
    try {
      const done = await api.installSkill(card.id);
      close();
      toast.undoable(
        done.updated
          ? t("skills.card.updated", { name: done.name, n: done.version })
          : t("skills.card.installed", { name: done.name }),
        () => {
          api
            .deleteSkill(done.id)
            .catch((e: unknown) => toast.failed(reasonOf(e)));
        },
      );
      installed(done.id);
    } catch (e) {
      setBusy(false);
      toast.failed(reasonOf(e));
    }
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
        {update ? (
          <Disclosure title={tr("skills.card.changes")} defaultOpen>
            <ChangeList changes={update.changes} />
          </Disclosure>
        ) : null}
      </div>
    </Dialog>
  );
}
