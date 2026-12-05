import "./parts.css";

/** A small dot on the waiting colour beside an entry: something new there (a new version by 「管理」). */
export function Dot({ label }: { label: string }) {
  return (
    <span className="ui-dot" role="img" aria-label={label} title={label} />
  );
}
