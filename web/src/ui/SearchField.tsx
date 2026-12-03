import { Search, X } from "lucide-react";
import type { ComponentProps } from "react";
import { useT } from "../i18n";
import "./form.css";

/** The one search box: a magnifier at the left, a clear button at the right once there is text. */
export function SearchField({
  label,
  value,
  onChange,
  placeholder,
  ...rest
}: Omit<ComponentProps<"input">, "value" | "onChange" | "aria-label"> & {
  label: string;
  value: string;
  onChange: (v: string) => void;
}) {
  const t = useT();
  return (
    <label className="ui-search">
      <Search size={16} aria-hidden="true" />
      <input
        type="search"
        aria-label={label}
        placeholder={placeholder ?? label}
        value={value}
        onChange={(e) => onChange(e.target.value)}
        {...rest}
      />
      {value ? (
        <button
          type="button"
          className="ui-search-clear"
          aria-label={t("common.clear")}
          title={t("common.clear")}
          onClick={() => onChange("")}
        >
          <X size={16} aria-hidden="true" />
        </button>
      ) : null}
    </label>
  );
}
