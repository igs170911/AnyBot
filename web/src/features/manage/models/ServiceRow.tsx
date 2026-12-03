import { Trash2 } from "lucide-react";
import { useState } from "react";
import { createPortal } from "react-dom";
import { t, useT } from "../../../i18n";
import { ApiError, api, type Provider } from "../../../lib/api";
import { localityLabel } from "../../../lib/destination";
import { BrandLogo } from "../../../ui/BrandLogo";
import { Dialog } from "../../../ui/Dialog";
import { ListRow } from "../../../ui/ListRow";
import { RowActions } from "../../../ui/RowActions";
import { StatusPill } from "../../../ui/StatusPill";
import { Tag } from "../../../ui/Tag";
import { toast } from "../../../ui/toastStore";
import { ServicePanel } from "./ServicePanel";
import { detailOf, statusOf } from "./status";

const PILL = { ok: "ok", bad: "error", "": "untested" } as const;

/** One service: the header line, and the panel under it when open. */
export function ServiceRow({
  p,
  open,
  onToggle,
  onChanged,
}: {
  p: Provider;
  open: boolean;
  onToggle: () => void;
  onChanged: () => Promise<void>;
}) {
  useT();
  const [note, setNote] = useState("");
  const [asking, setAsking] = useState(false);
  const st = statusOf(p);
  const local = p.locality === "local";

  async function remove() {
    setAsking(false);
    try {
      await api.deleteProvider(p.id);
      await onChanged();
      toast.undoable(t("models.row.deleted", { name: p.name }), () => {
        api
          .restoreProvider(p.id)
          .then(onChanged)
          .catch(() => toast.failed(t("models.row.restoreFailed")));
      });
    } catch (e) {
      setNote(e instanceof ApiError ? e.message : t("models.row.deleteFailed"));
    }
  }

  return (
    <li className="svc">
      <ListRow
        lead={<BrandLogo size={32} provider={p} />}
        title={p.name}
        meta={[detailOf(p)]}
        expanded={open}
        onToggle={onToggle}
        status={
          <>
            <Tag>{localityLabel(p.locality)}</Tag>
            {!local && (
              <Tag>
                {p.mode === "agent" ? t("models.row.subscription") : "API"}
              </Tag>
            )}
            {p.mode === "agent" && p.level && (
              <Tag>{t("models.row.level", { level: p.level })}</Tag>
            )}
            <StatusPill status={PILL[st.tone]}>{st.text}</StatusPill>
          </>
        }
        actions={
          open ? (
            <RowActions
              items={[
                {
                  icon: Trash2,
                  label: t("models.row.delete"),
                  danger: true,
                  onSelect: () => setAsking(true),
                },
              ]}
            />
          ) : undefined
        }
      />
      {open && (
        <ServicePanel
          p={p}
          onChanged={onChanged}
          note={note}
          setNote={setNote}
        />
      )}
      {asking &&
        createPortal(
          <Dialog
            title={t("models.row.confirmDelete", { name: p.name })}
            label={t("models.row.delete")}
            onClose={() => setAsking(false)}
            confirm={{
              label: t("models.row.delete"),
              onClick: () => void remove(),
              variant: "danger",
            }}
          >
            <p className="sub">{t("models.row.deleteBody")}</p>
          </Dialog>,
          document.body,
        )}
    </li>
  );
}
