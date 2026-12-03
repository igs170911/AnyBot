import { ChevronDown, ChevronRight, Ellipsis, Trash2 } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { t, useT } from "../../../i18n";
import { ApiError, api, type Provider } from "../../../lib/api";
import { localityLabel } from "../../../lib/destination";
import { BrandLogo } from "../../../ui/BrandLogo";
import { MENU, MenuItem } from "../../../ui/Menu";
import { usePlacement } from "../../../ui/usePlacement";
import { ServicePanel } from "./ServicePanel";
import { detailOf, statusOf } from "./status";

/** The 刪除 menu on an open service. */
function MoreMenu({
  p,
  onDeleted,
  onError,
}: {
  p: Provider;
  onDeleted: () => Promise<void>;
  onError: (m: string) => void;
}) {
  useT();
  const [open, setOpen] = useState(false);
  const box = useRef<HTMLDivElement>(null);
  const pop = usePlacement(open, box, { align: "end" });
  useEffect(() => {
    if (!open) return;
    const away = (e: MouseEvent) => {
      if (!(e.target instanceof Node && box.current?.contains(e.target)))
        setOpen(false);
    };
    const esc = (e: KeyboardEvent) => {
      if (e.key === "Escape") setOpen(false);
    };
    document.addEventListener("mousedown", away);
    document.addEventListener("keydown", esc);
    return () => {
      document.removeEventListener("mousedown", away);
      document.removeEventListener("keydown", esc);
    };
  }, [open]);

  async function remove() {
    setOpen(false);
    if (!window.confirm(t("models.row.confirmDelete", { name: p.name })))
      return;
    try {
      await api.deleteProvider(p.id);
      await onDeleted();
    } catch (e) {
      onError(e instanceof ApiError ? e.message : t("models.row.deleteFailed"));
    }
  }

  return (
    <div className="more" ref={box}>
      <button
        type="button"
        className="icon-btn"
        aria-label={t("models.row.more")}
        aria-haspopup="menu"
        aria-expanded={open}
        onClick={() => setOpen(!open)}
      >
        <Ellipsis size={18} />
      </button>
      {open && (
        <div className={MENU} role="menu" ref={pop}>
          <MenuItem
            icon={Trash2}
            label={t("models.row.delete")}
            danger
            onSelect={() => void remove()}
          />
        </div>
      )}
    </div>
  );
}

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
  return (
    <li className={open ? "svc open" : "svc"}>
      <div className="svc-head">
        <button
          type="button"
          className="service-row"
          aria-expanded={open}
          onClick={onToggle}
        >
          <BrandLogo size={36} provider={p} />
          <span className="svc-main">
            <span className="svc-name">
              <b>{p.name}</b>
              <span className={local ? "tag local" : "tag"}>
                {localityLabel(p.locality)}
              </span>
              {!local && (
                <span className="tag">
                  {p.mode === "agent" ? t("models.row.subscription") : "API"}
                </span>
              )}
              {p.mode === "agent" && p.level && (
                <span className="tag level">
                  {t("models.row.level", { level: p.level })}
                </span>
              )}
            </span>
            <span className="meta svc-detail">{detailOf(p)}</span>
          </span>
          <span className={`pill ${st.tone}`}>{st.text}</span>
          {open ? (
            <ChevronDown size={18} className="chev" />
          ) : (
            <ChevronRight size={18} className="chev" />
          )}
        </button>
        {open && <MoreMenu p={p} onDeleted={onChanged} onError={setNote} />}
      </div>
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
