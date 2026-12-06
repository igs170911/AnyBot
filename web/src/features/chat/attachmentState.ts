import { useCallback, useState } from "react";
import { t } from "../../i18n";
import { ApiError, type AttachmentInfo, api } from "../../lib/api";
import { gateError } from "../../lib/gateText";

/** Largest file, in bytes: the same on a computer and a phone. */
export const MAX_FILE_BYTES = 50 * 1024 * 1024;

/** The red line for a file that is too big, or "" if it fits. */
export function tooBig(f: { name: string; size: number }): string {
  return f.size > MAX_FILE_BYTES
    ? t("chat.files.tooBig", { name: f.name })
    : "";
}

/** "1.5 MB", "12 KB", "300 B". */
export function humanSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

/** A name for a picture pasted from the clipboard, which has none of its own. */
export function pastedName(f: File, n: number): string {
  if (f.name && f.name !== "image.png") return f.name;
  const ext = f.type.split("/")[1] ?? "png";
  return t("chat.files.pasted", { suffix: n > 0 ? `-${n + 1}` : "", ext });
}

/** The files waiting to go with the next message. */
export function useAttachments(bot?: number) {
  const [files, setFiles] = useState<AttachmentInfo[]>([]);
  const [busy, setBusy] = useState(0);
  const [error, setError] = useState("");

  const add = useCallback(
    async (list: File[]) => {
      setError("");
      for (const f of list) {
        const big = tooBig(f);
        if (big) {
          setError(big);
          continue;
        }
        setBusy((n) => n + 1);
        try {
          const a = await api.uploadAttachment(f, bot);
          setFiles((cur) => [...cur, a]);
        } catch (e) {
          setError(
            e instanceof ApiError
              ? gateError(e.message)
              : t("chat.files.uploadFailed"),
          );
        } finally {
          setBusy((n) => n - 1);
        }
      }
    },
    [bot],
  );
  const remove = useCallback((id: string) => {
    setFiles((cur) => cur.filter((f) => f.id !== id));
    setError("");
  }, []);
  const clear = useCallback(() => {
    setFiles([]);
    setError("");
  }, []);
  return { files, busy: busy > 0, error, add, remove, clear };
}
