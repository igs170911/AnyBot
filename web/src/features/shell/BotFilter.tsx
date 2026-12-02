import { Search, X } from "lucide-react";
import { useT } from "../../i18n";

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
    <label className="bot-filter">
      <Search size={15} aria-hidden="true" />
      <input
        type="text"
        aria-label={t("shell.filter")}
        placeholder={t("shell.filter")}
        value={value}
        onChange={(e) => onChange(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Escape") onChange("");
        }}
      />
      {value ? (
        <button
          type="button"
          className="icon-btn"
          aria-label={t("shell.filterClear")}
          onClick={() => onChange("")}
        >
          <X size={14} />
        </button>
      ) : null}
    </label>
  );
}
