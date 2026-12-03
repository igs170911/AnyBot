import { useT } from "../i18n";
import "./parts.css";

/** Grey bars while a list or card loads (no spinner). */
export function Skeleton({ rows = 3 }: { rows?: number }) {
  const t = useT();
  return (
    <div className="ui-skeleton" role="status" aria-label={t("common.loading")}>
      {[...Array(rows).keys()].map((n) => (
        <i key={n} />
      ))}
    </div>
  );
}
