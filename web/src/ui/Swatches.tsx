import { Check } from "lucide-react";
import { useId } from "react";
import "./swatches.css";

export type Swatch<T extends string> = {
  value: T;
  /** Read out and shown on hover. */
  label: string;
  /** Any CSS colour, e.g. `var(--accent-moss)`. */
  color: string;
};

/** Pick one colour from a row of dots; the chosen one has a ring and a check. */
export function Swatches<T extends string>({
  label,
  value,
  options,
  onChange,
}: {
  label: string;
  value: T;
  options: Swatch<T>[];
  onChange: (v: T) => void;
}) {
  const name = useId();
  return (
    <fieldset className="swatches">
      <legend className="sr-only">{label}</legend>
      {options.map((o) => (
        <label
          key={o.value}
          className={o.value === value ? "on" : ""}
          title={o.label}
          style={{ "--sw": o.color } as React.CSSProperties}
        >
          <input
            type="radio"
            name={name}
            value={o.value}
            aria-label={o.label}
            checked={o.value === value}
            onChange={() => onChange(o.value)}
          />
          {o.value === value && <Check size={14} aria-hidden />}
        </label>
      ))}
    </fieldset>
  );
}
