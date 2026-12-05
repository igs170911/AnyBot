import "./eventChip.css";

/**
 * Pick any of a few short choices shown as round buttons in a row, such as
 * the days of the week of a schedule (wiki 17 FR-sch-18). Picked ones are dark.
 */
export function DayToggles<T extends string>({
  label,
  value,
  options,
  onChange,
}: {
  label: string;
  value: T[];
  options: { value: T; label: string }[];
  onChange: (v: T[]) => void;
}) {
  return (
    <fieldset className="day-toggles">
      <legend className="sr-only">{label}</legend>
      {options.map((o) => {
        const on = value.includes(o.value);
        return (
          <button
            key={o.value}
            type="button"
            className={on ? "day-toggle on" : "day-toggle"}
            aria-pressed={on}
            onClick={() =>
              onChange(
                on
                  ? value.filter((v) => v !== o.value)
                  : options
                      .map((x) => x.value)
                      .filter((v) => v === o.value || value.includes(v)),
              )
            }
          >
            {o.label}
          </button>
        );
      })}
    </fieldset>
  );
}
