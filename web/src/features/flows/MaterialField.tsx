import { Check, FileText } from "lucide-react";
import { useEffect, useState } from "react";
import { useT } from "../../i18n";
import { activityApi, type FileInfo } from "../../lib/activityApi";
import { Button } from "../../ui/Button";
import { Dialog } from "../../ui/Dialog";
import { FieldRow } from "../../ui/FieldRow";
import { RowButton } from "../../ui/RowButton";
import { SearchField } from "../../ui/SearchField";

/** 素材: files from the files page handed to the next step; 「選檔案」 picks them. */
export function MaterialField({
  files,
  set,
}: {
  files: string[];
  set: (f: string[]) => void;
}) {
  const t = useT();
  const [open, setOpen] = useState(false);
  const [all, setAll] = useState<FileInfo[]>([]);
  const [q, setQ] = useState("");
  useEffect(() => {
    activityApi
      .files({ q: q || undefined })
      .then((r) => setAll(r.files))
      .catch(() => setAll([]));
  }, [q]);
  const name = (id: string) => all.find((f) => f.id === id)?.name ?? id;
  const toggle = (id: string) =>
    set(files.includes(id) ? files.filter((x) => x !== id) : [...files, id]);
  return (
    <FieldRow label={t("flows.field.files")} stacked>
      <ul className="fl-files">
        {files.map((id) => (
          <li key={id}>
            <FileText size={16} aria-hidden="true" />
            {name(id)}
          </li>
        ))}
      </ul>
      <Button onClick={() => setOpen(true)}>{t("flows.field.addFiles")}</Button>
      {open ? (
        <Dialog
          title={t("flows.field.pickFiles")}
          onClose={() => setOpen(false)}
          confirm={{ label: t("common.done"), onClick: () => setOpen(false) }}
        >
          <SearchField label={t("flows.search")} value={q} onChange={setQ} />
          <div className="fl-file-pick">
            {all.map((f) => (
              <RowButton
                key={f.id}
                className="fl-file-row"
                aria-pressed={files.includes(f.id)}
                onClick={() => toggle(f.id)}
              >
                <FileText size={16} aria-hidden="true" />
                <span>{f.name}</span>
                {files.includes(f.id) ? (
                  <Check size={16} aria-label={t("common.done")} />
                ) : null}
              </RowButton>
            ))}
          </div>
        </Dialog>
      ) : null}
    </FieldRow>
  );
}
