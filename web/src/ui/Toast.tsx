import { Check, CircleAlert } from "lucide-react";
import { useT } from "../i18n";
import { dismissToast, useToasts } from "./toastStore";
import "./ui.css";

/** Where toasts show: mounted once, at the bottom of the page. */
export function ToastHost() {
  const list = useToasts();
  return (
    <div className="toasts" role="status" aria-live="polite">
      {list.map((x) => (
        <ToastView key={x.id} toast={x} />
      ))}
    </div>
  );
}

/** One toast (also used on its own by the design sheet). */
export function ToastView({
  toast,
}: {
  toast: {
    id: number;
    kind: "saved" | "error";
    text: string;
    retry?: () => void;
    undo?: () => void;
  };
}) {
  const t = useT();
  return (
    <div className={`toast toast-${toast.kind}`}>
      {toast.kind === "saved" ? <Check size={16} /> : <CircleAlert size={16} />}
      <span>{toast.text}</span>
      {toast.retry ? (
        <button
          type="button"
          onClick={() => {
            dismissToast(toast.id);
            toast.retry?.();
          }}
        >
          {t("ui.toast.retry")}
        </button>
      ) : null}
      {toast.undo ? (
        <button
          type="button"
          onClick={() => {
            dismissToast(toast.id);
            toast.undo?.();
          }}
        >
          {t("ui.toast.undo")}
        </button>
      ) : null}
    </div>
  );
}
