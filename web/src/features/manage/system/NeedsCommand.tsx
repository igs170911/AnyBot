import { Copy } from "lucide-react";
import { useState } from "react";
import { useT } from "../../../i18n";
import { copyText } from "../../../lib/clipboard";
import { IconButton } from "../../../ui/IconButton";
import "./needs.css";

/** The install command to run in a terminal, with copy: when no password window could be shown here. */
export function NeedsCommand({ command }: { command: string }) {
  const t = useT();
  const [copied, setCopied] = useState(false);
  return (
    <div className="needs-command" data-testid="needs-command">
      <p className="sub">{t("system.needs.needRoot")}</p>
      <div className="needs-command-row">
        <code>{command}</code>
        <IconButton
          icon={Copy}
          label={t("system.needs.copy")}
          onClick={() => void copyText(command).then(setCopied)}
        />
      </div>
      {copied ? (
        <p className="sub" role="status">
          {t("system.needs.copied")}
        </p>
      ) : null}
    </div>
  );
}
