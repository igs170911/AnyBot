import { Check, Copy } from "lucide-react";
import { useState } from "react";
import { t, useT } from "../../../i18n";
import { copyText } from "../../../lib/clipboard";

/** One revealed value, with a button that copies it. */
export function SecretValue({ text }: { text: string }) {
  useT();
  const [copied, setCopied] = useState(false);
  return (
    <>
      <code className="secret-plain">{text}</code>
      <button
        type="button"
        className="icon-btn"
        aria-label={t("security.recovery.copy")}
        title={t("security.recovery.copy")}
        onClick={async () => {
          setCopied(await copyText(text));
          setTimeout(() => setCopied(false), 1500);
        }}
      >
        {copied ? <Check size={14} /> : <Copy size={14} />}
      </button>
    </>
  );
}
