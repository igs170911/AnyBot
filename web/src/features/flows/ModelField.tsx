import { useState } from "react";
import { useT } from "../../i18n";
import type { Provider } from "../../lib/api";
import { FieldRow } from "../../ui/FieldRow";
import { ModelPicker } from "../../ui/ModelPicker";
import { TextField } from "../../ui/TextField";

/** A model for a card: the one picker, and 「手動輸入」 for a name the list lacks. */
export function ModelField({
  label,
  providers,
  value,
  pick,
}: {
  label: string;
  providers: Provider[];
  value: { provider_id: number; model: string };
  pick: (provider_id: number, model: string) => void;
}) {
  const t = useT();
  const [typing, setTyping] = useState(false);
  const pid = value.provider_id || providers[0]?.id || 0;
  return (
    <FieldRow label={label} stacked>
      <ModelPicker
        label={label}
        providers={providers}
        value={value.model ? { ...value, thinking: "auto" } : null}
        onPick={(p, m) => {
          setTyping(false);
          pick(p, m);
        }}
        onManual={() => setTyping(true)}
      />
      {typing ? (
        <TextField
          aria-label={t("flows.field.model")}
          value={value.model}
          autoFocus
          onChange={(e) => pick(pid, e.target.value)}
        />
      ) : null}
    </FieldRow>
  );
}
