import { useT } from "../../i18n";
import { RAIL_PLACES } from "../../lib/places";

/** The pages at the bottom of the rail: they stay in sight however many Bots there are. */
export function RailEntries(props: {
  view: string;
  /** Only faces: the words are the tooltip. */
  compact: boolean;
  close: () => void;
}) {
  const t = useT();
  return (
    <ul className="entries rail-entries">
      {RAIL_PLACES.map(({ id, label, Icon, href, also }) => {
        const on = props.view === id || also?.includes(props.view);
        return (
          <li key={id}>
            <a
              href={href}
              className={on ? "on" : ""}
              aria-current={on ? "page" : undefined}
              onClick={props.close}
              title={props.compact ? t(label) : undefined}
              aria-label={props.compact ? t(label) : undefined}
            >
              <Icon size={18} />
              <span className="rail-label">{t(label)}</span>
            </a>
          </li>
        );
      })}
    </ul>
  );
}
