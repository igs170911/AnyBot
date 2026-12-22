import { CircleAlert, CircleCheck } from "lucide-react";
import { useT } from "../../i18n";
import { codedText } from "../../lib/codedText";
import type { Check } from "./setupState";

/** What the service at an address answered; "下一步" (or the scan) asks it. */
export function CheckLine({ check }: { check?: Check }) {
  const t = useT();
  if (!check) return null;
  if (check === "trying")
    return <p className="setup-check">{t("setup.trying")}</p>;
  return check.ok ? (
    <p className="setup-check msg ok">
      <CircleCheck size={16} />
      {t("setup.connected", { n: check.models.length })}
    </p>
  ) : (
    <p className="setup-check msg bad">
      <CircleAlert size={16} />
      {codedText(check.error.message)}
    </p>
  );
}
