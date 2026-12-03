import { Trash2 } from "lucide-react";
import { useState } from "react";
import { t, useT } from "../../../i18n";
import { ApiError, api, type Provider } from "../../../lib/api";
import { localityLabel } from "../../../lib/destination";
import { BrandLogo } from "../../../ui/BrandLogo";
import { ListRow } from "../../../ui/ListRow";
import { RowActions } from "../../../ui/RowActions";
import { StatusPill } from "../../../ui/StatusPill";
import { Tag } from "../../../ui/Tag";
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
  const st = statusOf(p);
  const local = p.locality === "local";

  async function remove() {
    if (!window.confirm(t("models.row.confirmDelete", { name: p.name })))
      return;
    try {
      await api.deleteProvider(p.id);
      await onChanged();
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
                  onSelect: () => void remove(),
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
    </li>
  );
}
