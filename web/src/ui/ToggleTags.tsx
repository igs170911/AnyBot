import "./toggleTags.css";

/**
 * Kinds that can each be shown or hidden, as pills in a row: a dot in the
 * kind's colour (so it is the legend too), its name and how many there are.
 * Picked ones are solid, the others faded.
 */
export function ToggleTags<T extends string>({
  label,
  value,
  options,
  onChange,
}: {
  label: string;
  value: T[];
  /** `color`: a variable of `theme/`, such as `--blue`. */
  options: { value: T; label: string; color?: string; count?: number }[];
  onChange: (v: T[]) => void;
}) {
  return (
    <fieldset className="ui-toggle-tags">
      <legend className="sr-only">{label}</legend>
      {options.map((o) => {
        const on = value.includes(o.value);
        return (
          <button
            key={o.value}
            type="button"
            className={on ? "ui-toggle-tag on" : "ui-toggle-tag"}
            aria-pressed={on}
            onClick={() =>
              onChange(
                options
                  .map((x) => x.value)
                  .filter((v) => (v === o.value ? !on : value.includes(v))),
              )
            }
          >
            {o.color ? (
              <i style={{ background: `var(${o.color})` }} aria-hidden="true" />
            ) : null}
            {o.label} {o.count !== undefined ? <span>{o.count}</span> : null}
          </button>
        );
      })}
    </fieldset>
  );
}
