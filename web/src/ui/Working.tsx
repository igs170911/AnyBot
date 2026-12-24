import "./working.css";

/** A bar that moves while something is being done; it never says how much is left, because nothing knows. */
export function Working({ label }: { label: string }) {
  return (
    <span className="ui-working" role="progressbar" aria-label={label}>
      <i />
    </span>
  );
}
