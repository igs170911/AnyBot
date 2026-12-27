import { Copy } from "lucide-react";
import { useT } from "../../../i18n";
import { copyText } from "../../../lib/clipboard";
import { FieldRow } from "../../../ui/FieldRow";
import { IconButton } from "../../../ui/IconButton";
import { StatusPill } from "../../../ui/StatusPill";
import { toast } from "../../../ui/toastStore";

/** Chrome's own page with the switch: a web page cannot link to it, so it is copied. */
const SWITCH = "chrome://inspect/#remote-debugging";

/** Whether Bots can drive the person's own Chrome, and how to let them. */
export function PersonChrome({ on }: { on: boolean }) {
  const t = useT();
  const copy = async () => {
    if (await copyText(SWITCH)) toast.saved(t("security.browser.personCopied"));
  };
  return (
    <FieldRow
      label={t("security.browser.person")}
      hint={
        on
          ? t("security.browser.personOnHint")
          : t("security.browser.personOffHint", { url: SWITCH })
      }
    >
      <StatusPill status={on ? "ok" : "untested"}>
        {t(on ? "security.browser.personOn" : "security.browser.personOff")}
      </StatusPill>
      {on ? null : (
        <IconButton
          icon={Copy}
          label={t("security.browser.personCopy")}
          onClick={() => void copy()}
        />
      )}
    </FieldRow>
  );
}
