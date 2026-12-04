import { type ReactNode, useEffect, useState } from "react";
import { activityApi, type FileInfo, fileUrl } from "../../lib/activityApi";
import { humanBytes } from "../../lib/activityState";
import { KindIcon } from "./fileBits";
import { FilePreview } from "./LazyFilePreview";
import "./files.css";

/** A link a Bot wrote that points at one of its output files, as a small card. */
export function FileLinkCard({
  id,
  children,
}: {
  id: string;
  children?: ReactNode;
}) {
  const [file, setFile] = useState<FileInfo | null | undefined>(undefined);
  const [open, setOpen] = useState(false);
  useEffect(() => {
    let live = true;
    activityApi
      .file(id)
      .then((r) => live && setFile(r.file))
      .catch(() => live && setFile(null));
    return () => {
      live = false;
    };
  }, [id]);
  if (!file) return <span>{children}</span>;
  return (
    <>
      <button type="button" className="file-link" onClick={() => setOpen(true)}>
        <KindIcon kind={file.kind} size={16} />
        <b>{file.name}</b>
        <span className="sub">{humanBytes(file.bytes)}</span>
      </button>
      {open ? (
        <FilePreview
          file={{
            name: file.name,
            mime: file.mime,
            kind: file.kind,
            bytes: file.bytes,
            sha12: file.sha12,
            viewUrl: fileUrl(file.id, "view"),
            downloadUrl: fileUrl(file.id, "download"),
          }}
          onClose={() => setOpen(false)}
        />
      ) : null}
    </>
  );
}
