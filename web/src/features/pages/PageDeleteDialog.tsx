import { useT } from "../../i18n";
import { Dialog } from "../../ui/Dialog";

/** Confirmation dialog before permanently deleting a standalone Page. */
export function PageDeleteDialog({
  title,
  busy,
  onClose,
  onConfirm,
}: {
  title: string;
  busy?: boolean;
  onClose: () => void;
  onConfirm: () => void;
}) {
  const t = useT();
  return (
    <Dialog
      title={t("pages.deleteTitle")}
      onClose={onClose}
      confirm={{
        label: t("pages.deleteConfirm"),
        variant: "danger",
        disabled: busy,
        onClick: onConfirm,
      }}
    >
      <p className="sub">{t("pages.deleteBody", { title })}</p>
    </Dialog>
  );
}
