import { useT } from "../../i18n";
import { isEscape } from "../../lib/ime";
import { SearchField } from "../../ui/SearchField";

/** The box above the Bot list (shown once there are more than eight Bots). */
export function BotFilter({
  value,
  onChange,
}: {
  value: string;
  onChange: (q: string) => void;
}) {
  const t = useT();
  return (
    <SearchField
      label={t("shell.filter")}
      value={value}
      onChange={onChange}
      onKeyDown={(e) => {
        if (isEscape(e)) onChange("");
      }}
    />
  );
}
