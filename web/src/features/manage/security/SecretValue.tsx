import { Check, Copy } from "lucide-react";
import { useState } from "react";
import { t, useT } from "../../../i18n";
import { copyText } from "../../../lib/clipboard";
import { IconButton } from "../../../ui/IconButton";

/** One revealed value, with a button that copies it. */
export function SecretValue({ text }: { text: string }) {
  useT();
  const [copied, setCopied] = useState(false);
  return (
    <>
      <code className="secret-plain">{text}</code>
      <IconButton
        icon={copied ? Check : Copy}
        label={t("security.recovery.copy")}
        onClick={async () => {
          setCopied(await copyText(text));
          setTimeout(() => setCopied(false), 1500);
        }}
      />
    </>
  );
}
